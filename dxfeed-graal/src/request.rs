//! The future of a network request.

use std::any::Any;
use std::fmt;
use std::future::Future;
use std::panic::{self, AssertUnwindSafe};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

use dxfeed_graal_sys as sys;

use crate::Promise;
use crate::error::{Error, Result};
use crate::handle::Handle;
use crate::isolate::{self, call};
use crate::terminate::{self, Terminate};

/// The future of a network request, such as
/// [`HistoryEndpoint::get_time_series_async`](crate::history::HistoryEndpoint::get_time_series_async): the request runs
/// on another thread, and the future becomes ready with its result.
///
/// The request starts at once, before the first poll. It keeps what it needs from the object that started it, so
/// dropping that object afterwards does not fail it. What a drop of the future does depends on the request:
///
/// - The requests of a [`HistoryEndpoint`](crate::history::HistoryEndpoint) and the reads of an
///   [`InstrumentProfileReader`](crate::ipf::InstrumentProfileReader) have timeouts and run on threads of the SDK, by
///   default at most 16 of each at once in the process; further ones wait for a free thread. Dropping the future
///   cancels the request without blocking: it closes the connection and frees the thread. A request that still
///   resolves the host name or connects ends when that step ends, by the connect timeout at the latest.
/// - The requests of a [`PriceLevelService`](crate::orcs::PriceLevelService) run on threads of their own, which the
///   SDK cannot interrupt. Dropping the future drops the result, and the thread stays until the request ends: by its
///   answer, by a timeout of the service or by [`close`](crate::orcs::PriceLevelService::close).
///
/// So an async timeout of a whole request is a timer of the runtime that drops the future when it fires.
/// [`system::shutdown`](crate::system::shutdown) makes a pending future ready with [`Error::ShutDown`]; a request made
/// later is ready with it at once and is not sent.
///
/// It works on any executor and needs no cargo feature. Polling after the future gave its result panics, and so does
/// polling the future of a request that panicked, with the payload of that panic.
#[must_use = "dropping the future cancels the request or loses its result"]
pub struct RequestFuture<T> {
    shared: Arc<Shared<T>>,
    /// Whether the future gave its result.
    taken: bool,
    /// The promise of a request that the SDK can cancel.
    promise: Option<Handle<sys::dxfg_v4_promise_t>>,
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
    fn new() -> Arc<Self> {
        Arc::new(Shared {
            state: Mutex::new(State {
                outcome: None,
                waker: None,
            }),
        })
    }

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
        let (future, shared) = match RequestFuture::register() {
            Ok(registered) => registered,
            Err(ended) => return ended,
        };
        let worker = shared.clone();
        let spawned = thread::Builder::new()
            .name("dxfeed-graal-request".into())
            .spawn(move || worker.finish(outcome_of(request)));
        if let Err(e) = spawned {
            shared.finish(Outcome::Done(Err(Error::Io(Arc::new(e)))));
        }
        future
    }

    /// Starts a request of the SDK that gives a promise. `take` reads the result of the completed promise, on the
    /// thread that completes it. An error of `start` is the result of the future.
    pub(crate) fn from_promise(
        start: impl FnOnce() -> Result<Handle<sys::dxfg_v4_promise_t>>,
        take: impl FnOnce(*mut sys::dxfg_v4_promise_t) -> Result<T> + Send + 'static,
    ) -> Self {
        let (mut future, shared) = match RequestFuture::register() {
            Ok(registered) => registered,
            Err(ended) => return ended,
        };
        let worker = shared.clone();
        let started = start().and_then(|handle| {
            let promise = Promise::<()>::without_feed(handle);
            let added = promise.when_done(move |promise| {
                worker.finish(outcome_of(|| match promise.get_result() {
                    Ok(_) => take(promise.as_promise()),
                    // The SDK cancels the requests in flight before the shutdown ends their futures.
                    Err(_) if isolate::shut_down() => Err(Error::ShutDown),
                    Err(error) => Err(error),
                }));
            });
            if added.is_err() {
                crate::error_manager::report_release("RequestFuture", promise.cancel());
            }
            added.map(|()| promise.into_handle())
        });
        match started {
            Ok(handle) => future.promise = Some(handle),
            Err(error) => shared.finish(Outcome::Done(Err(error))),
        }
        future
    }

    /// A pending future registered for shutdown, with its state; `Err` has a future that is ready with
    /// [`Error::ShutDown`], as shutdown has begun and nothing may be sent.
    fn register() -> std::result::Result<(Self, Arc<Shared<T>>), Self> {
        let shared = Shared::new();
        terminate::register(&shared);
        let future = RequestFuture {
            shared: shared.clone(),
            taken: false,
            promise: None,
        };
        if future.is_done() {
            Err(future)
        } else {
            Ok((future, shared))
        }
    }
}

/// A timeout of the SDK in whole milliseconds, rounded up, where 0 means no timeout; one over 24 days is 24 days.
pub(crate) fn timeout_millis(timeout: Duration) -> i32 {
    i32::try_from(timeout.as_nanos().div_ceil(1_000_000)).unwrap_or(i32::MAX)
}

/// Runs `request` and catches its panic.
fn outcome_of<T>(request: impl FnOnce() -> Result<T>) -> Outcome<T> {
    match panic::catch_unwind(AssertUnwindSafe(request)) {
        Ok(result) => Outcome::Done(result),
        Err(payload) => Outcome::Panicked(payload),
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
        // A pending request keeps the state until it ends: drop the waker now.
        let (waker, pending) = {
            let mut state = crate::lock(&self.shared.state);
            (state.waker.take(), !self.taken && state.outcome.is_none())
        };
        drop(waker);
        if pending
            && let Some(promise) = &self.promise
            && !isolate::exiting()
        {
            let p = promise.as_ptr();
            // Outside the lock: the cancel runs the handler of the promise on this thread, which sets the outcome.
            // SAFETY: the promise is live.
            let cancelled = call(|t| unsafe { sys::dxfg_v4_Promise_cancel(t, p) });
            crate::error_manager::report_release("RequestFuture", cancelled);
        }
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
