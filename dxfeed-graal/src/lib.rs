//! Safe Rust API for dxFeed market data over the dxFeed Graal Native SDK.
//!
//! The API follows Semantic Versioning (see [Stability](#stability)). It covers the dxFeed Java API 3.360
//! wherever the SDK exports it; the README lists the Java members that are left out or wait for new SDK exports.
//!
//! The names follow the dxFeed Java API: [`DXEndpoint`], [`DXFeed`], [`DXFeedSubscription`], [`DXPublisher`], with
//! methods in snake case: `addEventListener` is [`add_event_listener`](DXFeedSubscription::add_event_listener) and
//! `getFeed` is [`get_feed`](DXEndpoint::get_feed). The Java names are search aliases in the documentation.
//!
//! # Example
//!
//! Print the quotes of a symbol until Enter is pressed:
//!
//! ```no_run
//! use dxfeed_graal::DXEndpoint;
//! use dxfeed_graal::event::Quote;
//!
//! fn main() -> dxfeed_graal::Result<()> {
//!     let endpoint = DXEndpoint::create()?;
//!     let subscription = endpoint.get_feed().create_subscription::<Quote>()?;
//!     subscription.add_event_listener(|quotes| {
//!         for quote in quotes {
//!             println!("{quote}");
//!         }
//!     })?;
//!     subscription.add_symbols(["AAPL"])?;
//!     endpoint.connect("demo.dxfeed.com:7300")?;
//!     std::io::stdin().read_line(&mut String::new()).ok();
//!     endpoint.close_and_await_termination()
//! }
//! ```
//!
//! A quote prints as Java prints it: `Quote{AAPL, eventTime=0, time=20241004-093000.000, timeNanoPart=0, ...}`.
//! A subscription to several event types, [`DXFeed::create_subscription_with_types`], gives its listeners an
//! [`EventRef`] to match. All 27 event types of the SDK are mapped; see [`event`].
//!
//! The last event of a [`LastingEvent`](event::LastingEvent) type, such as a quote, comes from the local cache with
//! [`DXFeed::get_last_event_if_subscribed`] and [`DXFeed::get_last_event`], or from the uplink with
//! [`DXFeed::get_last_event_promise`], whose [`Promise`] is waited for with a timeout:
//!
//! ```no_run
//! use std::time::Duration;
//!
//! use dxfeed_graal::DXEndpoint;
//! use dxfeed_graal::event::Quote;
//!
//! fn main() -> dxfeed_graal::Result<()> {
//!     let endpoint = DXEndpoint::create()?;
//!     endpoint.connect("demo.dxfeed.com:7300")?;
//!     let quote = endpoint.get_feed().get_last_event_promise::<Quote>("AAPL")?.wait(Duration::from_secs(10))?;
//!     println!("{quote}");
//!     endpoint.close_and_await_termination()
//! }
//! ```
//!
//! The default feed of the process, [`DXFeed::get_instance`], connects to the address in the `dxfeed.address` system
//! property or in the `dxfeed.properties` file. System properties come from the code, from the
//! `dxfeed.system.properties` file and from the `DXFEED_*` environment variables (see [`system`]):
//!
//! ```no_run
//! use dxfeed_graal::event::Quote;
//! use dxfeed_graal::{DXFeed, system};
//!
//! fn main() -> dxfeed_graal::Result<()> {
//!     system::set_property("dxfeed.address", "demo.dxfeed.com:7300")?;
//!     let subscription = DXFeed::get_instance()?.create_subscription::<Quote>()?;
//!     subscription.add_event_listener(|quotes| quotes.for_each(|quote| println!("{quote}")))?;
//!     subscription.add_symbols(["AAPL"])?;
//!     std::io::stdin().read_line(&mut String::new()).ok();
//!     Ok(())
//! }
//! ```
//!
//! # How-to
//!
//! The common tasks have short examples on the items that do them; the `samples` directory of the repository has
//! complete programs.
//!
//! - Subscribe, add and change symbols, close; several event types at once: [`DXFeedSubscription`].
//! - Events from a time on, such as candles or time and sales: [`DXFeedTimeSeriesSubscription`]; a history in one
//!   request: [`DXFeed::get_time_series_promise`].
//! - The orders of one source, all the symbols, a time-series symbol: [`Symbol`].
//! - Candle symbols with a period, a price, an exchange or a session: [`CandleSymbol`](event::CandleSymbol).
//! - Read the fields of events, keep copies, use event flags: [`event`]; the main fields of
//!   [`Quote`](event::Quote), [`Trade`](event::Trade), [`TimeAndSale`](event::TimeAndSale), [`Order`](event::Order),
//!   [`Candle`](event::Candle) and [`Series`](event::Series).
//! - The last event of a symbol and other requests: [`Promise`], several at once: [`Promises`]; in async code: the
//!   [Async](#async) section.
//! - Conflate events or limit their batches: [`SubscriptionController`].
//! - Order books: [`OrderBookModel`](model::OrderBookModel), [`MarketDepthModel`](model::MarketDepthModel) and their
//!   lists, [`ObservableListModel`](model::ObservableListModel).
//! - Whole transactions and snapshots: [`IndexedTxModel`](model::IndexedTxModel),
//!   [`TimeSeriesTxModel`](model::TimeSeriesTxModel), [`IndexedEventTxModel`](model::IndexedEventTxModel); live
//!   lists: [`IndexedEventModel`](model::IndexedEventModel), [`TimeSeriesEventModel`](model::TimeSeriesEventModel).
//! - Publish events: [`DXPublisher::publish_events`]; poll events without listeners: [`event_queue`].
//! - Choose the threads of the listeners: [`Executor`], [`ManualExecutor`].
//! - Read instrument profiles: [`ipf`]; handle errors by their kind: [`Error`].
//! - Receive and publish many events: the [Performance](#performance) section.
//!
//! # Threads
//!
//! The SDK runs in a GraalVM isolate that the crate creates on first use and never tears down. A thread is attached to
//! it on its first call and detached when it exits. All types are `Send` and `Sync`.
//!
//! # Listeners
//!
//! A listener's closure runs on a thread of the endpoint's executor, its own threads by default or an [`Executor`]
//! thread pool, or inside [`ManualExecutor::process_all_pending`]. The calls of one listener do not overlap. The events
//! are valid during the call only; copy what you keep with `to_owned()`. A panic in a closure is caught and goes to
//! [`ErrorManager`].
//!
//! Without listeners, an [event queue](event_queue) gives the events of subscriptions to a thread of the application,
//! which polls them; the listeners of its subscriptions, and of the models and the collector on its executor, then run
//! inside the polls.
//!
//! Add listeners before symbols. Removing a listener or dropping its [`DXFeedSubscription`] waits for its running
//! calls, except inside a callback, and so does dropping the last owner of an endpoint with state listeners. So do not
//! hold a lock that a closure takes while doing that from another thread.
//!
//! # Async
//!
//! [`Promise`] and [`AnyOf`] implement [`IntoFuture`], so async code awaits them instead of
//! blocking a thread in [`wait`](Promise::wait). The futures work on any executor (tokio, async-std, smol or another);
//! the crate depends on no runtime and needs no cargo feature for them:
//!
//! ```no_run
//! use dxfeed_graal::event::Quote;
//! use dxfeed_graal::{DXFeed, Result};
//!
//! async fn last_quote(feed: &DXFeed) -> Result<Quote> {
//!     feed.get_last_event_promise::<Quote>("AAPL")?.await
//! }
//! ```
//!
//! A [`PromiseFuture`] keeps its promise: [`cancel`](PromiseFuture::cancel) makes it ready at once, so a timer of the
//! runtime that cancels it is the async timeout. Dropping the future does not cancel the request, closing the endpoint
//! leaves a pending request pending, and [`system::shutdown`] makes pending futures ready with [`Error::ShutDown`]. A
//! worker thread of the runtime that polls a future is attached to the isolate, as any thread that calls the SDK is.
//!
//! The requests that block a thread for a network round trip have `_async` variants that return a
//! [`RequestFuture`]: [`get_time_series_async`](history::HistoryEndpoint::get_time_series_async)
//! of the history service, the requests of [`PriceLevelService`](orcs::PriceLevelService) and the reads of
//! [`InstrumentProfileReader`](ipf::InstrumentProfileReader) from an address. Dropping such a future cancels a
//! request of the first and the last one, which also have timeouts; it only drops the result of a request of
//! `PriceLevelService`, which ends by its timeouts or by the close of the service. The reads of an
//! [`IpfSymbolFilter`](ipf::IpfSymbolFilter) have no async variants: give them a thread of the application.
//!
//! A subscription turns into an [`EventStream`] of owned events with
//! [`into_stream`](DXFeedSubscription::into_stream), before its symbols are added:
//!
//! ```no_run
//! use dxfeed_graal::DXFeed;
//! use dxfeed_graal::event::Quote;
//!
//! async fn print_quotes(feed: &DXFeed) -> dxfeed_graal::Result<()> {
//!     let mut quotes = feed.create_subscription::<Quote>()?.into_stream()?;
//!     quotes.subscription().add_symbols(["AAPL"])?;
//!     while let Some(quote) = quotes.next().await {
//!         println!("{quote}");
//!     }
//!     Ok(())
//! }
//! ```
//!
//! Its buffer drops the oldest events when it is full; with [`StreamOptions::event_queue`] the events stay in the SDK
//! until the consumer waits for them, and the SDK keeps the last quote of each symbol meanwhile ([`StreamOptions`]).
//! The stream ends when it or its subscription is closed, when its endpoints are closed and on [`system::shutdown`].
//! The cargo feature `stream` implements `futures_core::Stream` for it.
//!
//! A [`SharedEventQueue`](event_queue::SharedEventQueue) turns into a [`TaggedEventStream`] with
//! [`into_stream`](event_queue::SharedEventQueue::into_stream): it yields the events of all the subscriptions attached
//! to the queue with their tags, takes them only while the consumer waits, as an event-queue stream does, and runs the
//! work of the executor of the queue meanwhile. It ends when it or its queue is closed and on [`system::shutdown`].
//!
//! The models stream whole items into a [`ModelStream`](model::ModelStream), built in place of their listener:
//! `build_stream` of the builders of [`IndexedTxModel`](model::IndexedTxModel) and
//! [`TimeSeriesTxModel`](model::TimeSeriesTxModel) yields a [`Transaction`](model::Transaction) per transaction or
//! snapshot, and `build_stream` of [`MarketDepthModel`](model::MarketDepthModel) or
//! [`OrderBookModel::into_stream`](model::OrderBookModel::into_stream) yields [`BookSides`](model::BookSides), the
//! whole book after a change. A model stream never splits an item: when its consumer lags, a snapshot drops the
//! buffered transactions of its source and a book replaces the buffered book, and otherwise the buffer grows. It ends
//! as an event stream does.
//!
//! # Performance
//!
//! The SDK handles events as Java objects, so every event is converted on its way in and out. The numbers below show
//! what that costs. They are the medians of five rounds, in two runs, of a release build with
//! [`TimeAndSale`](event::TimeAndSale) events of up to 1000 symbols on a [`Role::LocalHub`] endpoint, without a
//! network, on a laptop in ordinary use (Intel Core i7-1165G7, Windows 11, December 2026). Single rounds differed by a
//! factor of two or more, so take the numbers as a guide and measure your own load; the `NetTest` tool of the
//! repository measures it over a connection.
//!
//! **Publish in batches.** A call of [`publish_events`](DXPublisher::publish_events) has a fixed cost besides the cost
//! of its events:
//!
//! | Events per call | Published by one thread, million events per second |
//! |---|---|
//! | 1 | 0.6 - 0.7 |
//! | 10 | 1.3 - 1.6 |
//! | 100 | 1.7 - 1.9 |
//! | 1000 | 1.6 |
//! | 10 000 | 1.1 - 1.4 |
//!
//! Nothing was subscribed there. Over a loopback connection to a Java consumer, batches of 10, 100 and 1000 trades went
//! at 0.49, 0.74 and 0.83 million events per second (single runs, November 2026). So collect from 100 to 1000 events
//! when they arrive fast enough, and do not hold back an event to fill a batch when its delay matters more. The Java
//! API publishes faster, as its events cross no border: 3.5 million trades per second from one thread with nothing
//! subscribed, against 1.2 million of this crate in the same measurement.
//!
//! **Read events in place, copy what you keep.** A listener gets views of the memory of the SDK, such as
//! [`QuoteRef`](event::QuoteRef) or [`EventRef`]. Reading the symbol and two numbers of an event took about 20 ns, a
//! copy with `to_owned()` 110 - 125 ns. The whole way from the publisher to the listener took about 1000 ns per event,
//! so copies are seldom what limits an application; filter before copying when the listener keeps only a few events.
//! The event queues and the streams give owned events, so they copy every one.
//!
//! **A listener or an event queue** is a choice of threads, not of speed: both delivered about 1 million events per
//! second, and an event alone arrived after 30 - 85 µs, with no difference between the two beyond the spread of the
//! rounds. A [queue](event_queue) suits an application that handles events on a thread of its own; between the polls
//! the SDK conflates the quotes and the other lasting events. A listener that takes long holds a thread of the executor
//! of its endpoint: hand the work over, or give the endpoint an [`Executor`] with more threads, so that its other
//! listeners go on.
//!
//! **Receive less.** With [`set_aggregation_period`](DXFeedSubscription::set_aggregation_period) the SDK gathers the
//! events for a period before it calls the listeners, and conflates the quotes and the other lasting events meanwhile.
//!
//! **Large IPF files** are read a few times faster as [handles](ipf::InstrumentProfileHandle), which copy no profile.
//!
//! **The variant of the SDK.** The default library is built with GraalVM Community Edition at `-O3`. The variants
//! `oracle` and `oracle-g1`, built with Oracle GraalVM, have another compiler and, for the second one, the G1 garbage
//! collector. There are no measurements of them with this crate yet. To compare them on your load, select one with the
//! environment variable `DXFEED_GRAAL_SDK_VARIANT` of the build. The README of the repository describes them.
//!
//! # Errors
//!
//! Every fallible call returns [`Result`]. A Java exception becomes [`Error::Java`] with its class, message, stack
//! trace and causes; invalid arguments, such as strings with NUL bytes, are rejected before any SDK call. A wait that
//! times out returns [`Error::Timeout`].
//!
//! A method that calls the SDK returns [`Result`], getters included, since any call into Java may throw; one that only
//! reads the state that the crate keeps, such as [`AnyOf::is_done`] or a field of an event, returns its value.
//! Instants are `i64` milliseconds since the Unix epoch, as in Java; spans of time are
//! [`Duration`](std::time::Duration)s, and the periods that Java gives as `TimePeriod` are [`TimePeriod`]s.
//!
//! # Closing and exit
//!
//! Close an endpoint with [`DXEndpoint::close_and_await_termination`], which waits for the notifications already
//! scheduled, or with [`DXEndpoint::close`], which does not; dropping its last handle closes it as well. The process
//! may also exit with open endpoints and running listeners: from the moment it starts exiting, listeners are no longer
//! called and destructors no longer call the SDK.
//!
//! [`system::shutdown`] is an advanced function with no counterpart in the other dxFeed APIs: it stops all listeners
//! and closes all endpoints of the process, the default one included; afterwards nothing new can be created.
//!
//! # Deployment
//!
//! The SDK library is linked dynamically and must be found at run time; see the README of the repository.
//!
//! # Stability
//!
//! The crate follows Semantic Versioning since 1.0.0: a patch release fixes bugs, a minor release adds to the API and
//! may move to a newer SDK, and only a major release breaks code that builds against the public API.
//!
//! - The event types, [`InstrumentProfile`](ipf::InstrumentProfile), [`Symbol`],
//!   [`PollResult`](event_queue::PollResult) and the enums that mirror Java enums are `#[non_exhaustive]`: a minor
//!   release may add fields and variants as the SDK and the Java API grow. Make an event with `new` and field writes,
//!   and match these enums with a wildcard arm.
//! - The feature `experimental` is outside this promise: its items wrap SDK functions that the SDK may change in a
//!   minor release, so they may change in a minor release of the crate too.
//! - Items hidden from the documentation are not part of the API.
//! - The behavior that comes from the SDK and the Java API follows them: a newer SDK may fix or change it. The texts of
//!   `Debug` and of the errors may change in any release; `Display` of the events follows Java `toString`.
//! - The feature `stream` implements the `Stream` trait of futures-core 0.3. A futures-core 1.0 will get a feature of
//!   its own; the 0.3 one stays until the next major release.
//! - Raising the minimum supported Rust version is a minor release, never a patch.
//!
//! The README of the repository covers the versions of `dxfeed-graal-sys` and of the SDK.
#![warn(missing_docs, missing_debug_implementations)]

mod auth_token;
mod connector;
mod endpoint;
mod error;
mod error_manager;
pub mod event;
pub mod event_queue;
mod executor;
mod feed;
#[cfg(feature = "experimental")]
pub mod feed_filter;
pub mod glossary;
mod handle;
pub mod history;
pub mod ipf;
mod isolate;
mod listener;
pub mod logging;
mod login_handler;
pub mod model;
mod observable;
pub mod ondemand;
pub mod orcs;
mod promise;
mod publisher;
pub mod qds;
#[cfg(feature = "experimental")]
pub mod qtp;
pub mod redact;
pub(crate) mod request;
pub mod schedule;
mod stream;
mod subscription;
mod subscription_controller;
mod symbol;
pub mod system;
mod terminate;
mod time_format;
mod time_period;
mod time_zone;

pub use auth_token::AuthToken;
#[cfg(feature = "experimental")]
pub use connector::{ConnectionError, ConnectionErrorCategory};
pub use connector::{
    MessageConnector, MessageConnectorIoStatistics, MessageConnectorKind, MessageConnectorState,
    MessageConnectorStatistics,
};
pub use endpoint::{DXEndpoint, DXEndpointBuilder, Role, State};
pub use error::{Error, JavaException, JavaExceptionClass, Result};
pub use error_manager::{ErrorInfo, ErrorManager};
pub use event::{Event, EventKind, EventRef, EventType, Events, SubscriptionItem};
pub use executor::{Executor, ManualExecutor};
pub use feed::DXFeed;
pub use login_handler::{LoginHandler, LoginRequest};
pub use observable::{Observable, ObservableSubscription, ObservableSubscriptionChangeListener};
pub use promise::{AnyOf, AnyOfFuture, Promise, PromiseFuture, PromiseResult, Promises};
pub use publisher::DXPublisher;
pub use request::RequestFuture;
pub use stream::{EventStream, StreamOptions, TaggedEventStream};
pub use subscription::{DXFeedSubscription, DXFeedTimeSeriesSubscription, ListenerId};
pub use subscription_controller::SubscriptionController;
pub use symbol::Symbol;
pub use time_format::TimeFormat;
pub use time_period::{TimePeriod, TimePeriodInfo};
pub use time_zone::TimeZone;

/// Hooks for the tests of this crate. Not part of the API: they may change or go away in any release.
#[doc(hidden)]
pub mod __private {
    pub use crate::event::sdk_event::live_events;
    pub use crate::handle::live_handles;
}

/// Locks `mutex`, ignoring poisoning: the data it guards stays consistent when a holder panics.
fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Returns the value of `cell`, setting it to the result of `init` under `guard` if it is empty. A failed `init` leaves
/// the cell empty, so that the next call tries again.
fn get_or_try_init<'a, T, E>(
    cell: &'a std::sync::OnceLock<T>,
    guard: &std::sync::Mutex<()>,
    init: impl FnOnce() -> std::result::Result<T, E>,
) -> std::result::Result<&'a T, E> {
    if let Some(value) = cell.get() {
        return Ok(value);
    }
    let _guard = lock(guard);
    if let Some(value) = cell.get() {
        return Ok(value);
    }
    let value = init()?;
    Ok(cell.get_or_init(|| value))
}
