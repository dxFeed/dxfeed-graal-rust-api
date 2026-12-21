//! The future of a blocking network request that runs on a thread of its own.

use std::any::Any;
use std::fmt;
use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;

use crate::error::{Error, Result};
use crate::terminate::{self, Terminate};

/// The future of a network request that blocks a thread in the SDK, such as
/// [`HistoryEndpoint::get_time_series_async`](crate::history::HistoryEndpoint::get_time_series_async): the request runs
/// on a thread of its own, and the future becomes ready with its result.
///
/// - The request keeps what it needs from the object that started it, so dropping or closing that object afterwards
///   does not invalidate it; closing a [`PriceLevelService`](crate::orcs::PriceLevelService) still fails its pending
///   requests, as it fails any request.
/// - Dropping the future does not stop the request, which the SDK cannot interrupt: its thread finishes it and drops
///   the result. An async timeout is a timer of the runtime that drops the future when it fires.
/// - Each request holds its thread until the SDK returns, also when its future is dropped, so retries against a server
///   that does not answer add threads; the requests of one `HistoryEndpoint` run one at a time.
/// - [`system::shutdown`](crate::system::shutdown) makes a pending future ready with [`Error::ShutDown`]. A request
///   made later is ready with it at once and is not sent.
///
/// It works on any executor and needs no cargo feature. Polling after the future gave its result panics, and so does
/// polling the future of a request that panicked, with the payload of that panic.
#[must_use = "futures do nothing unless polled"]
pub struct RequestFuture<T> {
    shared: Arc<Shared<T>>,
    /// Whether the future gave its result.
    taken: bool,
}

/// The state of a request, shared by its future, its thread and the shutdown registry.
struct Shared<T> {
    state: Mutex<State<T>>,
}

struct State<T> {
    outcome: Option<Outcome<T>>,
    /// The waker of the task that awaits the future.
    waker: Option<Waker>,
}

enum Outcome<T> {
    Done(Result<T>),
    Panicked(Box<dyn Any + Send>),
}

impl<T> Shared<T> {
    /// Sets the outcome unless there is one, and wakes the task after the lock is released.
    fn finish(&self, outcome: Outcome<T>) {
        let waker = {
            let mut state = crate::lock(&self.state);
            if state.outcome.is_some() {
                return;
            }
            state.outcome = Some(outcome);
            state.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T: Send> Terminate for Shared<T> {
    fn terminate(&self) {
        self.finish(Outcome::Done(Err(Error::ShutDown)));
    }
}

impl<T: Send + 'static> RequestFuture<T> {
    /// Runs `request` on a new thread; a thread that cannot be started is an [`Error::Io`] of the future.
    pub(crate) fn spawn(request: impl FnOnce() -> Result<T> + Send + 'static) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                outcome: None,
                waker: None,
            }),
        });
        terminate::register(&shared);
        if crate::lock(&shared.state).outcome.is_some() {
            // Made after shutdown: the future is ready with `ShutDown`, and the request is not sent.
            return RequestFuture { shared, taken: false };
        }
        let worker = shared.clone();
        let spawned = thread::Builder::new()
            .name("dxfeed-graal-request".into())
            .spawn(move || {
                let outcome = match panic::catch_unwind(AssertUnwindSafe(request)) {
                    Ok(result) => Outcome::Done(result),
                    Err(payload) => Outcome::Panicked(payload),
                };
                worker.finish(outcome);
            });
        if let Err(e) = spawned {
            shared.finish(Outcome::Done(Err(Error::Io(Arc::new(e)))));
        }
        RequestFuture { shared, taken: false }
    }
}

impl<T> RequestFuture<T> {
    /// Whether the future is ready: the request has finished, or [`system::shutdown`](crate::system::shutdown) has
    /// ended the wait.
    pub fn is_done(&self) -> bool {
        self.taken || crate::lock(&self.shared.state).outcome.is_some()
    }
}

impl<T> Future for RequestFuture<T> {
    type Output = Result<T>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        assert!(!self.taken, "RequestFuture polled after completion");
        let (outcome, replaced) = {
            let mut state = crate::lock(&self.shared.state);
            match state.outcome.take() {
                Some(outcome) => (Some(outcome), None),
                None => {
                    let replaced = match &state.waker {
                        Some(waker) if waker.will_wake(context.waker()) => None,
                        _ => state.waker.replace(context.waker().clone()),
                    };
                    (None, replaced)
                }
            }
        };
        // A waker is dropped outside the lock: its drop may run code of the runtime.
        drop(replaced);
        match outcome {
            None => Poll::Pending,
            Some(outcome) => {
                self.taken = true;
                match outcome {
                    Outcome::Done(result) => Poll::Ready(result),
                    Outcome::Panicked(payload) => panic::resume_unwind(payload),
                }
            }
        }
    }
}

impl<T> Drop for RequestFuture<T> {
    fn drop(&mut self) {
        // The thread of a pending request keeps the state until the request ends: drop the waker now.
        let waker = crate::lock(&self.shared.state).waker.take();
        drop(waker);
    }
}

impl<T> fmt::Debug for RequestFuture<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestFuture").field("done", &self.is_done()).finish()
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{self, AssertUnwindSafe};
    use std::pin::pin;
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};
    use std::thread::{self, Thread};
    use std::time::{Duration, Instant};

    use super::RequestFuture;
    use crate::error::{Error, Result};

    struct Unpark(Thread);

    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    /// Polls `future` on this thread until it is ready, at most 10 seconds.
    fn block_on<T>(future: RequestFuture<T>) -> Result<T> {
        let mut future = pin!(future);
        let waker = Waker::from(Arc::new(Unpark(thread::current())));
        let mut context = Context::from_waker(&waker);
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Poll::Ready(result) = future.as_mut().poll(&mut context) {
                return result;
            }
            assert!(Instant::now() < deadline, "the request is not ready within 10 s");
            thread::park_timeout(Duration::from_millis(100));
        }
    }

    #[test]
    fn the_future_gives_the_result_of_its_thread() {
        let future = RequestFuture::spawn(|| Ok(thread::current().name().map(str::to_owned)));
        assert_eq!(block_on(future).unwrap().as_deref(), Some("dxfeed-graal-request"));
        let failed = RequestFuture::<()>::spawn(|| Err(Error::Timeout));
        assert!(matches!(block_on(failed), Err(Error::Timeout)));
    }

    #[test]
    fn a_panic_of_the_request_panics_the_poll() {
        let future = RequestFuture::<()>::spawn(|| panic!("the request panicked"));
        let payload = panic::catch_unwind(AssertUnwindSafe(|| block_on(future))).unwrap_err();
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"the request panicked"));
    }

    #[test]
    fn polling_after_the_result_panics() {
        let mut future = RequestFuture::spawn(|| Ok(1));
        let waker = Waker::from(Arc::new(Unpark(thread::current())));
        let mut context = Context::from_waker(&waker);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !future.is_done() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        assert!(format!("{future:?}").contains("done: true"));
        assert!(matches!(pin!(&mut future).poll(&mut context), Poll::Ready(Ok(1))));
        assert!(future.is_done());
        let again = panic::catch_unwind(AssertUnwindSafe(|| pin!(&mut future).poll(&mut context)));
        assert!(again.is_err());
    }
}
