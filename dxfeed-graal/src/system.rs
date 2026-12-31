//! Java system properties of the SDK, its version and features, its runtime statistics, and its shutdown.
//!
//! When the SDK starts, as in the C++ and .NET APIs, it sets the system properties of the `dxfeed.system.properties`
//! file in the current directory, or of the file named by the `DXFEED_dxfeed.system.properties` environment variable,
//! and then those of the `DXFEED_<property>` environment variables, which override the file. The file holds `key=value`
//! lines read as the C++ API reads them: `#` and `;` start comments, also after a value, a key under a `[section]` line
//! is named `section:key`, and a repeated key keeps its first value. A missing file is not an error.
//!
//! Most properties take effect only when set before the first endpoint is created; the few that the isolate reads when
//! it starts, such as the heap size, go through [`set_isolate_arguments`].

use std::ffi::CString;
use std::ptr;
use std::sync::Mutex;
use std::time::Duration;

use dxfeed_graal_sys as sys;

use crate::error::{Error, Result, c_string};
use crate::isolate::{self, call};
use crate::listener;

/// Sets the Java system property `key` to `value` (`System.setProperty`).
pub fn set_property(key: &str, value: &str) -> Result<()> {
    let (key, value) = (c_string(key, "property key")?, c_string(value, "property value")?);
    // SAFETY: both strings are NUL-terminated and outlive the call.
    call(|t| unsafe { sys::dxfg_v4_system_set_property(t, key.as_ptr(), value.as_ptr()) })
}

/// Sets the Java system properties of the `(key, value)` pairs, in order, as [`set_property`] does.
///
/// A key or a value with a NUL byte returns [`Error::InvalidArgument`] before any property is set; a failure of the
/// SDK stops at that pair, so the pairs before it stay set.
pub fn set_properties<K: AsRef<str>, V: AsRef<str>>(properties: impl IntoIterator<Item = (K, V)>) -> Result<()> {
    let properties = properties
        .into_iter()
        .map(|(key, value)| {
            Ok((
                c_string(key.as_ref(), "property key")?,
                c_string(value.as_ref(), "property value")?,
            ))
        })
        .collect::<Result<Vec<(CString, CString)>>>()?;
    for (key, value) in &properties {
        // SAFETY: both strings are NUL-terminated and outlive the call.
        call(|t| unsafe { sys::dxfg_v4_system_set_property(t, key.as_ptr(), value.as_ptr()) })?;
    }
    Ok(())
}

/// Sets the arguments the isolate of the SDK is created with, as the command line of a Java program sets the options of
/// its virtual machine. It must be called before the first call of the SDK: once the isolate has been created, or its
/// creation has failed, it returns [`Error::IsolateCreated`]. A later call before that replaces the arguments.
///
/// The isolate takes the following arguments; it does not check the others:
///
/// - `-D<name>=<value>` sets a system property before anything else runs, such as `-Dlog.level=WARN`;
/// - `-Xmx<size>`, `-Xms<size>` and `-Xmn<size>` set the maximum, the initial and the young generation sizes of the
///   heap, such as `-Xmx1g`;
/// - `-Xss<size>` sets the stack size of the threads, such as `-Xss2m`;
/// - `-XX:<option>=<value>`, `-XX:+<option>` and `-XX:-<option>` set the options of the runtime.
///
/// An unknown `-XX:` option or a wrong size, such as `-Xmx64q`, makes the creation of the isolate fail: every call of
/// the SDK then returns [`Error::Graal`], and the isolate prints the reason to `stderr`. With the G1 GC of the
/// `oracle-g1` variant of the SDK ([`dxfeed_graal_sys::SDK_VARIANT`]) a wrong heap size ends the process with that
/// message instead. An argument with a NUL byte returns [`Error::InvalidArgument`].
///
/// ```no_run
/// use dxfeed_graal::{DXEndpoint, system};
///
/// # fn main() -> dxfeed_graal::Result<()> {
/// system::set_isolate_arguments(["-Xmx512m", "-Dlog.level=WARN"])?;
/// let endpoint = DXEndpoint::create()?;
/// # Ok(())
/// # }
/// ```
pub fn set_isolate_arguments<S: AsRef<str>>(arguments: impl IntoIterator<Item = S>) -> Result<()> {
    let arguments = arguments
        .into_iter()
        .map(|argument| c_string(argument.as_ref(), "isolate argument"))
        .collect::<Result<Vec<_>>>()?;
    isolate::set_arguments(arguments)
}

/// Returns the Java system property `key`, or `None` if it is not set (`System.getProperty`).
pub fn get_property(key: &str) -> Result<Option<String>> {
    let key = c_string(key, "property key")?;
    let mut value = ptr::null();
    // SAFETY: the key is NUL-terminated and the out-pointer is valid for writes.
    call(|t| unsafe { sys::dxfg_v4_system_get_property(t, key.as_ptr(), &mut value) })?;
    if value.is_null() {
        return Ok(None);
    }
    // SAFETY: the SDK wrote a NUL-terminated string that is released right after copying.
    let copy = unsafe { isolate::string(value) }.into_owned();
    // SAFETY: `value` came from dxfg_v4_system_get_property and is released once.
    crate::error_manager::report_release(
        "System",
        call(|t| unsafe { sys::dxfg_v4_system_release_property(t, value) }),
    );
    Ok(Some(copy))
}

/// The advanced revision of the SDK headers this crate was built for (`DXFG_V4_ADVANCED_REVISION`): the revision of
/// the experimental functions of the SDK. It is incremented when an experimental function changes incompatibly.
pub const ADVANCED_REVISION: i32 = sys::DXFG_V4_ADVANCED_REVISION as i32;

/// The names of the optional features of the SDK (the `DXFG_V4_FEATURE_` macros), for [`is_feature_supported`].
pub mod feature {
    /// The event queue: the events of subscriptions polled on the caller's thread.
    pub const EVENT_QUEUE: &str = "event_queue";
    /// The shared event queue: one queue for several subscriptions, with tags, and its executor.
    pub const SHARED_EVENT_QUEUE: &str = "shared_event_queue";
    /// The ready signal of an event queue: a file descriptor or a Windows event signalled when events arrive. It is
    /// experimental in the SDK.
    pub const EVENT_QUEUE_READY_SIGNAL: &str = "event_queue_ready_signal";
    /// The feed filters and their trackers. They are experimental in the SDK.
    pub const FEED_FILTER: &str = "feed_filter";
    /// The event peek of the time series transaction model. It is experimental in the SDK.
    pub const TIME_SERIES_TX_MODEL_EVENT_PEEK: &str = "time_series_tx_model_event_peek";
    /// The message connectors of an endpoint: their addresses, states, connection counts and statistics. Their
    /// listener is experimental in the SDK.
    pub const MESSAGE_CONNECTORS: &str = "message_connectors";
    /// The last connection error of a message connector and of an endpoint. It is experimental in the SDK.
    pub const CONNECTION_ERRORS: &str = "connection_errors";
    /// The runtime statistics of the isolate and its process
    /// ([`get_runtime_statistics`](super::get_runtime_statistics)).
    pub const RUNTIME_STATISTICS: &str = "runtime_statistics";
    /// The I/O statistics of a message connector
    /// ([`MessageConnector::get_io_statistics`](crate::MessageConnector::get_io_statistics)).
    pub const MESSAGE_CONNECTOR_IO_STATISTICS: &str = "message_connector_io_statistics";
    /// How the library was built and what runs it ([`get_build_info`](super::get_build_info)).
    pub const BUILD_INFO: &str = "build_info";
    /// The QTP writer (the module `qtp` with the cargo feature `experimental`); the module tells the same without
    /// the isolate. It is experimental in the SDK.
    pub const TAPE_WRITER: &str = "tape_writer";
    /// The control of a message connector: start, stop, restart, reconnect and the reconnect delay
    /// ([`MessageConnector::start`](crate::MessageConnector::start) and others).
    pub const MESSAGE_CONNECTOR_CONTROL: &str = "message_connector_control";
    /// The timeouts of the requests to the ORCS price level service
    /// ([`set_request_sending_timeout`](crate::orcs::PriceLevelService::set_request_sending_timeout) and
    /// [`set_request_running_timeout`](crate::orcs::PriceLevelService::set_request_running_timeout)).
    pub const ORCS_REQUEST_TIMEOUTS: &str = "orcs_request_timeouts";
    /// The reading of instrument profiles as a promise, with timeouts and a cancel: the `_async` reads of
    /// [`InstrumentProfileReader`](crate::ipf::InstrumentProfileReader).
    pub const IPF_READ_PROMISE: &str = "ipf_read_promise";
    /// The filter of the symbols of an instrument profile source: [`IpfSymbolFilter`](crate::ipf::IpfSymbolFilter).
    pub const IPF_SYMBOL_FILTER: &str = "ipf_symbol_filter";
    /// The check of schedule definitions and defaults without their use. It is experimental in the SDK and has no
    /// wrapper in this crate.
    pub const SCHEDULE_VERIFICATION: &str = "schedule_verification";
}

/// The keys of [`get_build_info`] (the `DXFG_V4_BUILD_INFO_` macros).
pub mod build_info {
    /// The version of QDS that the library is built with, such as `3.360`.
    pub const QD_VERSION: &str = "qd_version";
    /// The vendor and the version of the runtime that the library is built with, such as `GraalVM CE 25.0.1+8.1`.
    pub const VENDOR: &str = "vendor";
    /// The target machine of the build (`-march` of native-image), such as `compatibility` (the baseline CPU of the
    /// architecture) or `x86-64-v3`.
    pub const MARCH: &str = "march";
    /// The garbage collectors of the runtime, separated by `, `.
    pub const GC: &str = "gc";
}

/// Returns a value that tells how the library was built and what runs it, one of the [`build_info`] keys
/// (`dxfg_v4_system_get_build_info`), or `None` for a value that the library does not know and for an unknown key,
/// also an empty one.
///
/// A tool records the values next to its measurements, as the NetTest summary does. They are text for display and
/// records: it may change with the runtime or the build, so do not parse it. A key with a NUL byte returns
/// [`Error::InvalidArgument`].
///
/// ```no_run
/// use dxfeed_graal::system::{self, build_info};
///
/// # fn main() -> dxfeed_graal::Result<()> {
/// let qd_version = system::get_build_info(build_info::QD_VERSION)?;
/// println!("QDS {}", qd_version.as_deref().unwrap_or("unknown"));
/// # Ok(())
/// # }
/// ```
pub fn get_build_info(key: &str) -> Result<Option<String>> {
    let key = c_string(key, "build info key")?;
    // SAFETY: the key is NUL-terminated and outlives the call; the out-pointer is valid for writes.
    isolate::out_optional_string("System", |t, value| unsafe {
        sys::dxfg_v4_system_get_build_info(t, key.as_ptr(), value)
    })
}

/// The runtime statistics of the isolate of the SDK and of its process, from [`get_runtime_statistics`].
///
/// A value that the platform or the garbage collector does not give is `None`. The heap pool and collection values
/// follow the Serial GC of the SDK builds; a build with the G1 GC has none of them, and `allocated_bytes` is `None`
/// with the GraalVM of the SDK. The counters and times grow from the start of the isolate: the change between two
/// calls covers the time between them. Each value is read on its own, so a heap value and a collection count may come
/// from moments around one collection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct RuntimeStatistics {
    /// The bytes of the heap in use, garbage not yet collected included.
    pub heap_used_bytes: Option<u64>,
    /// The bytes of the heap taken from the system, `heap_used_bytes` or more.
    pub heap_committed_bytes: Option<u64>,
    /// The bytes the heap may grow to (`-Xmx`, by default a part of the physical memory).
    pub heap_max_bytes: Option<u64>,
    /// The incremental (young generation) collections.
    pub young_gc_count: Option<u64>,
    /// The total time of the incremental collections, with a step of a millisecond.
    pub young_gc_time: Option<Duration>,
    /// The collections of the whole heap.
    pub full_gc_count: Option<u64>,
    /// The total time of the collections of the whole heap, with a step of a millisecond.
    pub full_gc_time: Option<Duration>,
    /// The live threads of the isolate: its own threads and the attached native threads.
    pub thread_count: Option<u64>,
    /// The peak of `thread_count`.
    pub peak_thread_count: Option<u64>,
    /// The live daemon threads of the isolate; the attached native threads count as daemon threads.
    pub daemon_thread_count: Option<u64>,
    /// The threads started or attached in the isolate.
    pub total_started_thread_count: Option<u64>,
    /// The CPU time of the whole process, user plus system: every isolate of the process reports the same value. The
    /// step is the one of the system (15.625 ms on Windows).
    pub process_cpu_time: Option<Duration>,
    /// The time since the isolate started, with a step of a millisecond.
    pub uptime: Option<Duration>,
    /// The bytes allocated by all threads of the isolate.
    pub allocated_bytes: Option<u64>,
    /// The bytes in use in the eden space of the young generation.
    pub eden_used_bytes: Option<u64>,
    /// The bytes in use in the survivor space of the young generation.
    pub survivor_used_bytes: Option<u64>,
    /// The bytes in use in the old generation: its growth across collections shows objects that stay alive.
    pub old_used_bytes: Option<u64>,
    /// The processors available to the process, container limits considered: divide a CPU load by it to get the load
    /// per processor.
    pub available_processors: Option<u64>,
}

impl RuntimeStatistics {
    fn from_sys(stats: &sys::dxfg_v4_runtime_stats_t) -> Self {
        // The SDK gives -1 for a value it does not have.
        let value = |v: i64| u64::try_from(v).ok();
        let millis = |v: i64| value(v).map(Duration::from_millis);
        Self {
            heap_used_bytes: value(stats.heap_used_bytes),
            heap_committed_bytes: value(stats.heap_committed_bytes),
            heap_max_bytes: value(stats.heap_max_bytes),
            young_gc_count: value(stats.young_gc_count),
            young_gc_time: millis(stats.young_gc_time_ms),
            full_gc_count: value(stats.full_gc_count),
            full_gc_time: millis(stats.full_gc_time_ms),
            thread_count: value(stats.thread_count),
            peak_thread_count: value(stats.peak_thread_count),
            daemon_thread_count: value(stats.daemon_thread_count),
            total_started_thread_count: value(stats.total_started_thread_count),
            process_cpu_time: value(stats.process_cpu_time_ns).map(Duration::from_nanos),
            uptime: millis(stats.uptime_ms),
            allocated_bytes: value(stats.allocated_bytes),
            eden_used_bytes: value(stats.eden_used_bytes),
            survivor_used_bytes: value(stats.survivor_used_bytes),
            old_used_bytes: value(stats.old_used_bytes),
            available_processors: value(stats.available_processors),
        }
    }
}

/// Reads the runtime statistics of the isolate of the SDK and of its process: heap, garbage collections, threads,
/// process CPU time and uptime (`dxfg_v4_system_get_runtime_statistics`). In Java they come from `ManagementFactory`,
/// `ProcessHandle` and `Runtime.availableProcessors`.
///
/// Reading changes nothing. The first call prepares the sources and may take some milliseconds: call it once at
/// start-up to keep that out of a measurement. It also works after [`shutdown`].
pub fn get_runtime_statistics() -> Result<RuntimeStatistics> {
    let mut stats = sys::dxfg_v4_runtime_stats_t::default();
    // SAFETY: the out-pointer is valid for writes of the struct.
    call(|t| unsafe { sys::dxfg_v4_system_get_runtime_statistics(t, &mut stats) })?;
    Ok(RuntimeStatistics::from_sys(&stats))
}

/// Returns the version of the SDK release the loaded library belongs to (`dxfg_v4_system_get_version`).
pub fn get_version() -> Result<String> {
    // SAFETY: the out-pointer is valid for writes.
    isolate::out_string("System", |t, version| unsafe {
        sys::dxfg_v4_system_get_version(t, version)
    })
}

/// Returns the advanced revision of the loaded library: the revision of its experimental functions
/// (`dxfg_v4_system_get_advanced_revision`). The experimental functions behave as this crate expects only when it
/// equals [`ADVANCED_REVISION`].
pub fn get_advanced_revision() -> Result<i32> {
    let mut revision = 0;
    // SAFETY: the out-pointer is valid for writes.
    call(|t| unsafe { sys::dxfg_v4_system_get_advanced_revision(t, &mut revision) })?;
    Ok(revision)
}

/// Whether the loaded library supports the feature `name`, one of the [`feature`] names
/// (`dxfg_v4_system_is_feature_supported`). An unknown name, also an empty one, is not supported.
///
/// A name with a NUL byte returns [`Error::InvalidArgument`].
pub fn is_feature_supported(name: &str) -> Result<bool> {
    let name = c_string(name, "feature name")?;
    let mut supported = 0;
    // SAFETY: the name is NUL-terminated and outlives the call; the out-pointer is valid for writes.
    call(|t| unsafe { sys::dxfg_v4_system_is_feature_supported(t, name.as_ptr(), &mut supported) })?;
    Ok(supported != 0)
}

/// Shuts the SDK down (`dxfg_v4_system_shutdown`): stops the calls of all listeners, waiting for the running ones,
/// then closes all endpoints and waits for their termination. It also closes all event queues, also those created
/// later, which ends their polls, and makes the pending futures of promises and of async network requests
/// ([`RequestFuture`](crate::RequestFuture)) ready with [`Error::ShutDown`], also those created later; the promises
/// of feed requests themselves stay pending. The pending async requests of the history service and reads of instrument
/// profiles are cancelled, those of the price level service run on, and later ones are not sent. The
/// [event streams](crate::EventStream) end after their buffered events. It cannot be undone.
///
/// It is an advanced function with no counterpart in the other dxFeed APIs, for an orderly stop of everything at once.
/// An application usually closes its endpoints with
/// [`DXEndpoint::close_and_await_termination`](crate::DXEndpoint::close_and_await_termination) instead.
///
/// Afterwards every call that creates something (an endpoint, a feed, a subscription, a listener, an executor) returns
/// [`Error::ShutDown`]; existing values keep working, so dropping and closing them is safe. Calling it again, also from
/// several threads at once, waits for the first call and returns `Ok`.
///
/// It is not needed before the process exits: the exit does not wait for the SDK threads. Call it from a normal
/// context of the application: inside a listener it returns [`Error::InCallback`], and holding a lock that a listener
/// takes while calling it deadlocks. The endpoints' tasks are waited for as well; those of a
/// [`ManualExecutor`](crate::ManualExecutor) run on the calling thread meanwhile.
pub fn shutdown() -> Result<()> {
    static DONE: Mutex<bool> = Mutex::new(false);
    if isolate::in_callback() {
        return Err(Error::InCallback);
    }
    let mut done = crate::lock(&DONE);
    if *done {
        return Ok(());
    }
    isolate::set_shut_down();
    if isolate::isolate_created() {
        // SAFETY: no arguments besides the isolate thread.
        let shut_down = call(|t| unsafe { sys::dxfg_v4_system_shutdown(t) });
        // The SDK leaves pending promises pending and the subscriptions open: their futures and event streams end
        // here, also when it failed.
        crate::terminate::terminate_all();
        shut_down?;
        // Listeners removed inside callbacks are released before this returns.
        listener::drain_release_thread();
    }
    *done = true;
    Ok(())
}
