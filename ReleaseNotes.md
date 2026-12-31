## v3.0.0

* **\[MDAPI-861]\[RUST]** Moved to dxFeed Graal Native SDK 4.0.0 (QDS 3.360), `dxfeed-graal-sys` 3.0.0:
    * **Removed:** macOS x64 (the target `x86_64-apple-darwin`): the SDK has no library for Intel Macs any more, and the
      build stops with the list of the supported targets. The last version for them is 2.1.0.
    * **Removed** from `dxfeed-graal-sys`: the types `dxfg_v4_tape_writer_t`, `dxfg_v4_tape_record_t` and
      `dxfg_v4_tape_value_t`, the constants `DXFG_V4_TAPE_ERROR_*` and `DXFG_V4_TAPE_RECORD_DISCARDED`. The functions
      that the SDK removed have not been bound since they were deprecated.
    * New in `dxfeed-graal-sys`: `dxfg_v4_Schedule_verifySchedule` and `dxfg_v4_Schedule_verifyDefaults`, experimental
      in the SDK. `dxfeed-graal` does not wrap them, `system::feature::SCHEDULE_VERIFICATION` names their feature.
    * `system::ADVANCED_REVISION` is 2, since the SDK removed experimental functions.
    * README.md names macOS 14 as the oldest version, the minimum of the SDK; it said 11 before.
* **\[MDAPI-865]\[RUST]** The versioning rules say that a release which drops a supported platform is a major one.

### For integrators

* Migration from 2.1:
    * Depend on `dxfeed-graal = "3"`, and on `dxfeed-graal-build = "3"` if you use it. Their API has no other changes.
      On Intel Macs stay on 2.1.0.
    * With `dxfeed-graal-sys` used directly, replace the names `dxfg_v4_tape_*` and `DXFG_V4_TAPE_*` with those of
      `dxfg_v4_qtp_*` and `DXFG_V4_QTP_*`.

## v2.1.0

* **\[MDAPI-857]\[RUST]** Moved to dxFeed Graal Native SDK 3.21.2, `dxfeed-graal-sys` 2.0.1:
    * **Fixed:** dropping the `RequestFuture` of `InstrumentProfileReader::read_from_file*_async` over plain HTTP could
      close the connection of another request to the same server, which then failed with `Socket closed`. Such reads
      and the async history requests close their connections at the end, and other requests do not reuse them.
    * **Fixed:** such a request closes its connection at once after an HTTP error, a cancel during the sending does not
      let it be sent again, and a cancelled read of a local file does not leave the file open.
* **\[MDAPI-848]\[RUST]** **Removed:** the module `tape` (cargo feature `experimental`), whose names are deprecated
  since 2.0.0. See the steps below.
* **\[MDAPI-848]\[RUST]** CI: the RustSec advisories are checked weekly on main, not only when the code changes.
* **\[MDAPI-849]\[RUST]** Documentation:
    * The section Performance of the crate documentation: the batch size of publishing, borrowed events against copies, a
      listener against an event queue, with measurements.
    * Examples of `DXPublisher::publish_events`, `Error`, `Executor`, `ManualExecutor` and the module `ipf`.
    * README.md is shorter: the samples are listed in `samples/README.md` and the supported features in
      `docs/FEATURES.md`; the Async section leads to the crate documentation.
    * The links and the logo of README.md work on crates.io and docs.rs too.
* **\[MDAPI-855]\[RUST]** CI: the packaging jobs of the release workflow have names of their own, so that they no longer
  pass for the required checks of the same platform.

### For integrators

* Migration from 2.0:
    * Replace the names of the module `tape` with those of `qtp`: `TapeWriter` is `QtpWriter`, `TapeRecord` is
      `QtpRecord`, `TapeField` is `QtpField<'static>`, `TapeValue` is `QtpValue`, `TapeError` is `QtpError` and
      `TapeErrorCode` is `QtpErrorCode`. The other names are the same in both modules.

## v2.0.0

* **\[MDAPI-828]\[RUST]** Migrated to dxFeed Graal Native SDK 3.21.1 (QDS 3.360):
    * The endpoints of the roles `STREAM_FEED`, `STREAM_PUBLISHER` and `LOCAL_HUB` take the defaults of their
      properties from the system properties, as the endpoints of the other roles do.
    * New order sources `IndexedEventSource::TSX`, `tsx`, `TSXV` and `tsxv`.
    * `LoginHandler` and `LoginRequest` are stable and no longer need the cargo feature `experimental`.
    * `DXFeedSubscription::get_symbols` and `get_decorated_symbols` no longer corrupt the heap when another thread
      changes the symbols of the subscription at the same time.
    * The SDK masks the passwords and tokens of the addresses in the texts of its exceptions and in the records it
      gives to a logging handler. Its own log on the console or in `log.file` is not covered.
    * The library is built at `-O3`: it publishes and receives events with less CPU, and has about 94 MB instead of 55
      MB (macOS x64 stays at 66 MB). The README tells how to use the smaller `compact` archive.
    * The tape writer, now the QTP writer (cargo feature `experimental`, see MDAPI-832), takes the options of
      compressed and split tapes, time files and the message type of a tape, and has the records `Message` and
      `Configuration`; `SerialType::SerialObject` is the type of their objects.
    * New names in `system::feature`: `MESSAGE_CONNECTOR_CONTROL`, `ORCS_REQUEST_TIMEOUTS`, `IPF_READ_PROMISE` and
      `IPF_SYMBOL_FILTER`.
* **\[MDAPI-829]\[RUST]** Control of a message connector: `MessageConnector::start`, `stop`, `stop_and_wait`,
  `restart`, `reconnect`, `get_reconnect_delay` and `set_reconnect_delay`.
* **\[MDAPI-830]\[RUST]** Timeouts and a cancel of network requests:
    * `HistoryEndpointBuilder::with_connect_timeout`, `with_read_timeout` and `with_executor`;
      `InstrumentProfileReader::with_async_timeouts`; `PriceLevelService::set_request_sending_timeout` and
      `set_request_running_timeout`.
    * **Changed:** dropping the `RequestFuture` of `HistoryEndpoint::get_time_series_async` or of
      `InstrumentProfileReader::read_from_file*_async` cancels the request and closes its connection. Before, the
      request went on and only its result was dropped: keep the future if the request has to finish.
    * **Changed:** the async requests of one `HistoryEndpoint` run at the same time instead of one at a time.
      `with_executor` with a pool of one thread gives the old order.
    * **Changed:** the async history requests of all endpoints share a pool of 16 threads by default, and at most 16
      async reads of instrument profiles run at once; further ones wait. Before, each had a thread of its own.
    * **Changed:** `system::shutdown` cancels the async history requests and reads of instrument profiles in progress.
    * **Changed:** the `_async` reads of an `InstrumentProfileReader` do not update `get_last_modified` and
      `was_complete`: use the blocking read on a thread of the application where they matter.
* **\[MDAPI-831]\[RUST]** `ipf::IpfSymbolFilter`, a filter that accepts the symbols of an instrument profile source,
  such as `ipf[<address>,update=1h]`, and the sample `IpfSymbolFilterSample`.
* **\[MDAPI-832]\[RUST]** The module `qtp` replaces `tape` (cargo feature `experimental`):
    * `QtpWriter` writes to one or several parts: tapes and QD peers over the network (`host:port` connects, `:port`
      listens). `part_count`, `part_status` and `part_error` tell the state, the port, the counters and the last
      network error of a part.
    * `QtpScheme` and `QtpWriter::open_with_scheme` write records and fields other than those of the default dxFeed
      scheme; `find_record`, `records`, `record_name` and `fields` of a writer tell those of its scheme.
    * `QtpWriter::set_bytes` and `QtpValue::Bytes` set the serialized object of a `Message` or `Configuration` record.
    * **Changed:** the names of `tape` (`TapeWriter`, `TapeRecord`, `TapeError` and others) are deprecated aliases of
      those of `qtp`, and the next release does not have them. The variant `Error::Tape` is `Error::Qtp`, and its text
      starts with "QTP writer:".
    * **Changed:** an address `host:port` or `:port` without the prefix `tape:` is a network part and no longer a file,
      and an address in parentheses is a list of parts.
* **\[MDAPI-828]\[RUST]** **Deprecated:** macOS x64. SDK 3.22.0 no longer has it, and the release of this API on that
  SDK will not have it either.
* **\[MDAPI-834]\[RUST]** CI: the time limit of the `osx-x64` job is 90 minutes instead of 60.
* **\[MDAPI-785]\[RUST]** `Symbol`, `PollResult`, `InstrumentProfileField`, `InstrumentProfileType` and `RoundingMode`
  are `#[non_exhaustive]`, as the other enums: a minor release may add a variant.
* **\[MDAPI-785]\[RUST]** `dxfeed-graal-sys` no longer declares the functions that the SDK deprecates:
  `dxfg_v4_DXEndpoint_getInstanceWithRole` and the tape functions `dxfg_v4_tape_*`.

### For integrators

* Migration from 1.x:
    * Match the five enums above with a wildcard arm. In a poll loop, treat an unknown `PollResult` as `NoEvents`.
    * Keep the `RequestFuture` of a history request or of a profile read until it is ready if the request has to finish:
      dropping it now cancels the request.
    * If the async requests of one `HistoryEndpoint` have to run one after another, give it an executor with one thread
      (`HistoryEndpointBuilder::with_executor`).
    * After an `_async` read of an `InstrumentProfileReader`, do not rely on `get_last_modified` and `was_complete`:
      the blocking `read_from_file*` methods update them.
    * Raw bindings: call `dxfg_v4_DXEndpoint_createWithRole` instead of `dxfg_v4_DXEndpoint_getInstanceWithRole`; it
      does the same. Call the `dxfg_v4_qtp_*` twins of the `dxfg_v4_tape_*` functions, with the types and the
      constants of the same prefix.
    * A system property such as `dxfeed.wildcard.enable` or `dxscheme.nanoTime` now applies to the endpoints of the
      roles `STREAM_FEED`, `STREAM_PUBLISHER` and `LOCAL_HUB` too. To keep such an endpoint without it, set the opposite
      value with `DXEndpointBuilder::with_property`, which takes precedence.
    * Remove the feature `experimental` from the dependency if only `LoginHandler` needed it.
    * Replace the names of `tape` with those of `qtp` and `Error::Tape` with `Error::Qtp`. Write `tape:` before the
      name of a tape file that looks like `host:port` or `:port`, or that is in parentheses.
    * Look up a record of the QTP writer by name (`QtpRecord::find`) instead of keeping its `index()`: the numbers
      changed. Skip `Message` and `Configuration` when you write all the records into a text tape.

## v1.3.0

* **\[MDAPI-771]\[RUST]** An endpoint that the SDK fails to close stays open, so that `close` and the drop try
  again. A panic in a job of the thread that releases listeners in the background, such as in the drop of a closure,
  is reported to `ErrorManager` and no longer stops the thread.
* **\[MDAPI-772]\[RUST]** Event delivery: an event that cannot be copied and a NULL element of an event list are
  skipped and reported to `ErrorManager` instead of failing the whole list, and a listener that panicked is no longer
  left muted on its thread. The docs of `logging::set_handler` name the calls of the crate that a handler must not
  make.
* **\[MDAPI-773]\[RUST]** Lists: every list from the SDK is read with a guard against a negative size and a NULL
  array, and a list for the SDK (symbols, event types, profiles and others) longer than `i32::MAX` is
  `Error::InvalidArgument` instead of a truncated size. The event streams stop their polls also when the close of
  the endpoint panics. The docs of `MarketDepthModel` say that a listener owning the model keeps it alive.
* **\[MDAPI-774]\[RUST]** Dropping a `LoginHandler` (cargo feature `experimental`) clears its token first: a
  connection that it served works until it connects again and then fails to log in, instead of logging in with the
  last token.
* **\[MDAPI-775]\[RUST]** `Tools NetTest`: when its signal watcher cannot start, it warns and leaves Ctrl+C the
  default action, instead of taking the first Ctrl+C without stopping the run.
* **\[MDAPI-776]\[RUST]** Logins, passwords and tokens are masked in the texts that the crate takes from the SDK:
  the message and the stack trace of `JavaException` (and so the text of `Error`), the errors of `ErrorManager` and
  its default handler, the records of a `logging` handler, the connector addresses and the connection errors. The new
  module `redact` masks other texts the same way; the Tools use it. `AuthToken` displays its scheme only, as
  `Basic ****`, unlike Java's `toString` and as the .NET API does; its getters give the value. `LoginHandlerSample`
  takes its token from the environment variable `AUTH_TOKEN`. See Secrets in Texts in the README.
* **\[MDAPI-777]\[RUST]** CI: the crates go to crates.io through trusted publishing, with a token that lives 30
  minutes and appears only in a job that builds nothing; the crates are packed and built in a job before it, which
  cannot obtain a token. No crates.io token is stored. A release tag must be on a commit of `main`. `cargo deny` also
  checks the RustSec advisories, wildcard versions and the sources of the crates; for them the lockfile takes
  `serde_json` 1.0.157 (RUSTSEC-2026-0649, -0650, -0659, in the tests and xtask only) and drops the yanked `serde_core`
  1.0.229 and `owned_ttf_parser` 0.25.1 (with `ab_glyph` 0.2.33).
* **\[MDAPI-778]\[RUST]** The repository has a security policy (`SECURITY.md`: private reports through GitHub),
  Dependabot updates of the actions and the cargo dependencies, and `CODEOWNERS`. Each Tools and Samples archive of a
  release has a build provenance attestation (`gh attestation verify <archive> --repo dxFeed/dxfeed-graal-rust-api`).
  The release builds Linux archives in an Oracle Linux 8 image pinned by digest, and installs rustup there from a
  pinned `rustup-init` checked by its SHA-256. The crates `dxfeed-graal`, `dxfeed-graal-sys` and `dxfeed-graal-build`
  carry the `LICENSE` file.
* **\[MDAPI-784]\[RUST]** CI: a pull request that changes `ReleaseNotes.md` no longer runs the release workflow for that
  alone, which halves its macOS jobs; the CI workflow checks the release notes.
* **\[MDAPI-779]\[RUST]** The SDK download of `dxfeed-graal-sys`: HTTPS only, also in a redirect; the build unpacks
  the copy of the archive whose SHA-256 it has checked, and fails on an archive of more than 4096 entries or 1 GiB
  unpacked. `DXFEED_GRAAL_SDK_SHA256` must be 64 hex digits and gives a build warning. A cached archive that does not
  match is kept until a download replaces it. `dxfeed-graal` has the default feature `download`; turning the default
  features off builds without the HTTP, TLS and archive crates, with the SDK from `DXFEED_GRAAL_SDK_DIR`.
* **\[MDAPI-780]\[RUST]** With the cargo feature `experimental`, the isolate checks at start that the loaded SDK
  library has the advanced revision of the headers; with another one, every call returns the new
  `Error::LibraryMismatch` instead of calling experimental functions that may differ. The bindings of
  `dxfeed-graal-sys` leave out the functions that the SDK deprecates; `dxfg_v4_DXEndpoint_getInstanceWithRole` stays
  as a `#[deprecated]` declaration until the next major version. CI checks the bindings, the macro values and the
  feature names against the description of the SDK API (`xtask check-api`).
* **\[MDAPI-781]\[RUST]** New samples: `IpfWriteSample` writes instrument profiles to a file and reads them back,
  `DXFeedFilterSample` (cargo feature `experimental`) shows feed filters, and the window samples
  `DXFeedMarketDepthSample` (`OrderBookModel`) and `DXFeedPriceLevelBookSample` (cargo feature `gui`) show an order
  book and its price levels. The release archives have them. `PriceLevelBookSample` no longer loses a pending
  update when the aggregation period is set to zero.
* **\[MDAPI-782]\[RUST]** Async variants of the blocking network requests: `HistoryEndpoint::get_time_series_async`
  (as `GetTimeSeriesAsync` of the .NET API), `PriceLevelService::get_orders_async`, `get_quotes_async` and
  `get_auth_order_source_async`, and `InstrumentProfileReader::read_from_file_async` with its `_with_credentials` and
  `_with_token` forms. Each runs its request on a thread of its own and returns a `RequestFuture`, which works on any
  executor; dropping the future drops the result, not the request, and `system::shutdown` makes a pending one ready
  with `Error::ShutDown`. A request keeps its endpoint, client or reader until it ends, so dropping that meanwhile
  does not fail it.
* **\[MDAPI-783]\[RUST]** `Promise::completed` creates a promise that has completed with an event, a list of events or
  `()`, and `Promise::await_without_error` waits for a promise without taking its result: a timeout is `false`, not an
  error. The builders of the history endpoint and of the transactional and market depth models are `#[must_use]`. The
  docs on stability name the enums that are not `#[non_exhaustive]`: `InstrumentProfileField`, `InstrumentProfileType`,
  `RoundingMode`, `Symbol` and `PollResult`.
* **\[MDAPI-817]\[RUST]** Tests: three loopback tests no longer fail now and then. The NetTest and Diagnose tests
  spawn their child processes apart from the probe listeners of their free-port check, which on macOS a child could
  inherit and keep listening; the check also tries the IPv6 wildcard address. The consumer of the NetTest publisher
  test retries a refused connection after 200 ms, and the test of a connection closed by the publisher waits until
  the publisher has accepted it.
* **\[MDAPI-819]\[RUST]** Tests: the MSRV check (Rust 1.88) no longer warns that the archive limits of
  `dxfeed-graal-sys` are unused; their test checks them in a test function.
* **\[MDAPI-784]\[RUST]** An `ErrorManager` handler that is replaced while it runs, and whose drop panics, no longer
  aborts the process: every callback of the SDK runs under one guard that lets no panic out, and the drop of the
  handler is inside it. Each kind of callback has a test with a panicking closure. The tests take their ports from one
  helper outside the ephemeral ranges, and wait for conditions instead of fixed times where the SDK shows one.

### For integrators

* The API only grows. `dxfeed-graal-sys` is 1.3.0+sdk.3.20.0: the bindings of the same dxFeed Graal Native SDK 3.20.0
  as in 1.2.0. A direct call of `dxfg_v4_DXEndpoint_getInstanceWithRole` now gives a deprecation warning: call
  `dxfg_v4_DXEndpoint_createWithRole`, which does the same.
* The text of an `AuthToken` (`Display`, `to_string`) is now a mask such as `Basic ****`. Code that made the HTTP
  `Authorization` header of it must call `get_http_authorization`.
* Error texts, log records and connector addresses have `****` in the place of logins, passwords and tokens: code that
  compares or parses them may need a change.
* A dependency on `dxfeed-graal` with `default-features = false` no longer downloads the SDK: add the feature
  `download`, or set `DXFEED_GRAAL_SDK_DIR`.
* An `EventQueue`, a stream or a listener gets the events of a list also when one of them cannot be copied; the skipped
  one is reported to `ErrorManager`.

## v1.2.0

* **\[MDAPI-698]\[RUST]** The Oracle and Oracle G1 variants of the SDK: the environment variable
  `DXFEED_GRAAL_SDK_VARIANT` of the build selects the archive that `dxfeed-graal-sys` downloads, `ce` (the default),
  `oracle` or `oracle-g1`, each checked against its pinned SHA-256. The Oracle variants are built by Oracle GraalVM
  with `-O3`: on NetTest of the C++ API (Windows x64) the `oracle` variant publishes ~20 % more events per second
  with ~30 % lower latency, and its library is larger. `dxfeed_graal_sys::SDK_VARIANT` names the variant the crate
  links. See SDK Variants in the README.
    * `dxfeed-graal-sys` 1.2.0+sdk.3.20.0: the same bindings of the SDK 3.20.0, plus `SDK_VARIANT`.
* **\[MDAPI-697]\[RUST]** The tape writer of the SDK (module `tape`, with the cargo feature `experimental`) writes
  QD tapes, binary or text, without an endpoint and without the isolate: the same bytes that QD writes for the same
  records. `TapeRecord` finds a record of the default dxFeed scheme and lists its fields, `TapeWriter` writes records
  and batches, and `Error::Tape` reports the outcome of each record of a failed batch. See Tape Writer in the README
  and `TapeWriterSample`.
* **\[MDAPI-699]\[RUST]** `InstrumentProfileHandle` keeps an instrument profile in the SDK: the IPF reader, the
  writer, the collector with its listeners, and the schedule lookups take and give handles next to the Rust copies,
  so a large IPF file is read, filtered, written and looked up without copying every profile, a few times faster.
    * **\[MDAPI-709]\[RUST]** The collector keeps the profiles it stores unchanged: `view_as_handles` gives
      `CollectedInstrumentProfile`, a read-only handle, and `update_instrument_profile_handle(s)` take the handles
      by value.
* **\[MDAPI-696]\[RUST]** `Tools Diagnose` checks the way to the data of an address step by step: DNS, a TCP
  connect to each IP address, the states and the connection errors of the endpoint, the events of each type and the
  last event per symbol. It prints a report with a verdict, which is also the exit code: 0 DATA, 2 PARTIAL DATA,
  3 CONNECTED, NO DATA, 4 CANNOT CONNECT, 5 CANNOT RESOLVE, 1 an error. `--compare <address>` diagnoses a second
  address, `-o` writes the report to a file. It needs the cargo feature `experimental`, which the release archives
  have.
* **\[MDAPI-705]\[RUST]** The Tools mask logins, passwords and tokens: in the summary of `NetTest` (its arguments,
  the address and the connector addresses), in the error texts of every tool, in the background errors of `PerfTest`
  and `Tape`, and in `-D` properties and options such as `-Duser=`, `--login=` and `--password x`.
* **\[MDAPI-695]\[RUST]** `LoginHandlerSample` (cargo feature `experimental`): a login handler answers the login
  request of the server from another thread and renews the token every 3 seconds; without an address it runs
  offline against a local publisher that requires a login.
* **\[MDAPI-723]\[RUST]** The samples of the last trades and of a candle chart, as windows (`DXFeedTimeAndSalesSample`,
  `DXFeedCandleChartSample`, cargo feature `gui`, built with egui) and in the terminal
  (`TimeAndSalesConsoleSample`, `CandleChartConsoleSample`, cargo feature `tui`, built with ratatui). The release
  Samples archives have them.
* **\[MDAPI-741]\[RUST]** `OrderBookModelSample` builds an order book with `OrderBookModel` and chooses its orders
  with a filter and a lot size; without an address it runs offline against a local hub.
* **\[MDAPI-734]\[RUST]** Tests: the NetTest tape test reads the sequence of the last Trade line also when the
  millisecond of the trade time is 0.

### For integrators

* The API only grows; `dxfeed-graal-sys` is 1.2.0+sdk.3.20.0 (dxFeed Graal Native SDK 3.20.0, the same as 1.1.0).
* A process loads one SDK library: do not mix executables or libraries built with different SDK variants. With
  `oracle-g1`, the garbage collection values of `system::get_runtime_statistics()` are `None`, and a wrong heap size
  among the isolate arguments ends the process instead of failing the creation of the isolate.
* The window samples of the release archives need a display with OpenGL 2 or later (X11 or Wayland on Linux) and a
  system font (Segoe UI or Arial on Windows; Helvetica, SF or Arial on macOS; DejaVu Sans, Liberation Sans or Noto
  Sans on Linux).

## v1.1.0

* **\[MDAPI-686]\[RUST]** Migrated to dxFeed Graal Native SDK v3.20.0 (QDS 3.359).
    * The default trading schedules of QDS 3.359: US equities trade 23/5 from Sunday 2026-12-06 21:00 ET, so the
      trading day of `NewYorkETH`, `XNAS`, `EquityUS`, `ARCX` and the other US equity venues ends at 20:15 ET instead
      of midnight. New schedules for `XMOD`, `NEON`, `XCNQ`, `Gettex` and more (see the SDK release notes).
    * The API covers the dxFeed Java API 3.359.
    * `dxfeed-graal-sys` 1.1.0+sdk.3.20.0: the bindings of the SDK add experimental items only.
    * The docs of `DXPublisher::publish_events` state that the events of a closed endpoint are dropped silently, and
      those of `qds::Tools` and the README describe the limit of `connect` with a stream or history tape: a tape that
      falls behind drops its oldest records.
* **\[MDAPI-666]\[RUST]** Login handlers renew the token of a connection without a restart (`QDLoginHandler`, with
  the cargo feature `experimental`). `LoginHandler::new` takes an optional token and a closure that answers the login
  requests of a server, `address` appends `[login=callback:<name>]` to an address, and `set_token` replaces the token
  before it expires. A closure answers a `LoginRequest` with `complete` or `fail`, at once or later from another
  thread; a request dropped without an answer fails. See Login Handlers in the README.
* **\[MDAPI-687]\[RUST]** `Tools NetTest` keeps the whole tape: `p` waits until its endpoints have processed what was
  published before it closes them, warns that a tape with the role `PUBLISHER` drops records when it falls behind,
  and passes the `-D` properties to the builders of the endpoints with a `STREAM_*` role.
* **\[MDAPI-682]\[RUST]** `Tools PerfTest` reports the heap and the garbage collections of the isolate: the lines
  `Isolate heap used`, `Isolate GC count` and `Isolate GC time`, and five columns of the CSV output.
* **\[MDAPI-668]\[RUST]** `cargo run -p xtask -- set-version X.Y.Z [--sys A.B.C]` sets the versions of a release.

### For integrators

* Upgrade before Sunday 2026-12-06 21:00 ET for the new US equity days and sessions. The default schedules come with
  the QDS version of the SDK and apply to every date: 1.0.x gives the old days after that time, and this version gives
  the new ones also for earlier dates, so a trading day before 2026-12-07 ends at 20:15 ET here too. An application
  that cannot upgrade in time can load the new defaults with `Schedule::download_defaults` or
  `Schedule::set_defaults`.
* An address with `[login=callback:<password>]`, a basic login of a user named `callback`, now selects a login handler
  of that name and fails to connect if there is none: give such a user with `user=` and `password=` instead.
* The API only grows; `dxfeed-graal-sys` is 1.1.0+sdk.3.20.0 (dxFeed Graal Native SDK 3.20.0).

## v1.0.1

* **\[MDAPI-641]\[RUST]** `DXPublisher::publish_events` copies the strings of the events into reusable blocks
  instead of allocating a C string for each of them, and reuses the buffers of its thread: a published event takes
  less time.
* **\[MDAPI-653]\[RUST]** `Tools NetTest` publishes and receives Quote events (`--event Quote`), and its consumer
  can poll an event queue per instance instead of taking the events from a listener (`--delivery poll`): the
  optional features `quote` and `delivery` of the NetTest specification. The summary names the delivery in
  `config.delivery`.

### For integrators

* The API is the same as in 1.0.0. `dxfeed-graal-sys` stays `1.0.0+sdk.3.19.0` (dxFeed Graal Native SDK 3.19.0).

## v1.0.0

* **\[MDAPI-619]\[RUST]** Release 1.0.0: `dxfeed-graal` and `dxfeed-graal-build` follow Semantic Versioning, as the
  section Stability of the README describes. The alpha status is gone.
    * `dxfeed-graal-sys` has a version of its own from now on: a major one only when the SDK removes or changes a
      function that it exports. Its build metadata names the SDK, and a release that keeps it publishes nothing new.
    * The SemVer job of the CI fails on a breaking change of the public API (cargo-semver-checks).
* **\[MDAPI-631]\[RUST]** Migrated to dxFeed Graal Native SDK v3.19.0 (QDS 3.358).
    * The API covers the dxFeed Java API 3.358, whose public API is the same as that of 3.357.
    * The stable API uses no experimental SDK item: MDAPI-623 made stable the functions of the transactional models,
      `SubscriptionController`, the two subscription getters and the events `NuamOrder`, `NuamTrade`,
      `NuamTimeAndSale` and `OrderImbalance`.
    * `system::get_build_info` reads the build information of the SDK: the QDS version, the runtime vendor, the target
      machine and the garbage collectors (`system::build_info`), with `system::feature::BUILD_INFO`.
    * `DXEndpoint::close_and_await_termination` and `system::shutdown` run the tasks of a `ManualExecutor` on the
      calling thread while they wait (MDAPI-603): no other thread has to process the executor meanwhile.
* **\[MDAPI-613]\[RUST]** The public API is ready for SemVer.
    * The events, `InstrumentProfile`, the candle attributes and the enums that mirror Java enums are
      `#[non_exhaustive]`, so that the SDK and the Java API can grow them in a minor release.
    * The handle types print an opaque `Debug`; the public types are checked to be `Send` and `Sync`.
    * The test hooks `live_handles` and `live_events` moved into the hidden module `__private`.
* **\[MDAPI-614]\[RUST]** CI checks that the stable API uses no experimental SDK item (`xtask check-experimental`).
* **\[MDAPI-616]\[MDAPI-617]\[RUST]** The crate docs state when a method returns `Result` and which types carry times;
  the README and the crate docs have the section Stability.
* **\[MDAPI-628]\[RUST]** `Tools NetTest` takes `-h` and `-help` for `--help` anywhere outside the value of an option,
  and ends with the summary of `stopped_by_signal` on a signal while the symbols are read; a second signal ends the
  process at once.
* **\[MDAPI-631]\[RUST]** The summary of `Tools NetTest` has the QDS version and the build of the SDK
  (`tool.qd_version`, `tool.build`).
* **\[MDAPI-620]\[RUST]** Two rare test failures are fixed.

### For integrators

* Depend on `dxfeed-graal = "1"`. The crates use dxFeed Graal Native SDK 3.19.0: `dxfeed-graal-sys` is
  `1.0.0+sdk.3.19.0`. The minimum Rust version stays 1.88.
* Migration from 0.5:
    * Build an event or an `InstrumentProfile` with `new` and field writes instead of a struct literal:
      `let mut quote = Quote::new("AAPL"); quote.bid_price = 1.0;`.
    * Match the `#[non_exhaustive]` enums with a wildcard arm.
    * `live_handles` and `live_events` are not part of the API.

## v0.5.0

* **\[MDAPI-606]\[RUST]** Migrated to dxFeed Graal Native SDK v3.17.0.
    * The SDK reads the runtime statistics of its isolate (MDAPI-607) and keeps the last connection error that a second
      socket thread used to lose.
* **\[MDAPI-609]\[RUST]** Migrated to dxFeed Graal Native SDK v3.18.0.
    * `MessageConnector::get_io_statistics` reads the I/O statistics of a connector as `MessageConnectorIoStatistics`:
      the data and subscription records, the QTP bytes, the data lag and round-trip time sums in microseconds, and the
      open and closed connections. `system::feature::MESSAGE_CONNECTOR_IO_STATISTICS` names the feature for
      `is_feature_supported`.
    * A stopped connector reads 0 for its data records, also in `get_statistics`.
    * The SDK prints the reason of a rejected isolate option on macOS x64 too.
* **\[MDAPI-607]\[RUST]** `system::get_runtime_statistics` reads the runtime statistics of the isolate and its process
  as `RuntimeStatistics`: heap, garbage collections, threads, process CPU time and uptime. A value that the platform or
  the garbage collector does not give is `None`; times are `Duration`s. `system::feature::RUNTIME_STATISTICS` names the
  feature.
* **\[MDAPI-605]\[RUST]** The docs of `SharedEventQueue::get_executor`, `Promise::when_done` and `TaggedEventStream` say
  that the SDK never calls a promise handler that the executor of a closed queue runs, so its closure and its promise
  handle stay.
* **\[MDAPI-608]\[MDAPI-610]\[RUST]** `Tools NetTest` follows the NetTest specification `nettest/1` of the SDK.
    * The publisher mode `p` and the consumer mode `c`: the command line, the payload, the QD symbol set, the schedule
      rate limiter, the statistics lines and the exit codes of the specification, equal to those of the C and Java
      tools.
    * The consumer measures the end-to-end lag of every event and stops with `nano_missing` or `no_data` when the
      publisher sends no nanosecond time or no data.
    * `--summary` writes the JSON summary `nettest-summary/1`; `--metrics-port` serves the Prometheus metrics of the
      run, with the connector statistics of `get_io_statistics`.
    * `-X` and `-XX:` options go to the isolate; Ctrl+C and SIGTERM end the run with the last statistics and the
      summary.

### For integrators

* Depend on `dxfeed-graal = "0.5"`. The crates use dxFeed Graal Native SDK 3.18.0: `dxfeed-graal-sys` is
  `0.5.0+sdk.3.18.0`, and its bindings gain the runtime statistics and the I/O statistics of a message connector. The
  minimum Rust version stays 1.88.

## v0.4.0

* **\[DXFR-81]\[Rust]** Promises can be awaited in async code.
    * `Promise` and `AnyOf` implement `IntoFuture` (`PromiseFuture`, `AnyOfFuture`), so async code awaits them instead
      of blocking a thread in `wait`. The futures work on any executor (tokio, async-std, smol or another); the crate
      depends on no runtime and needs no cargo feature for them.
    * `PromiseFuture::cancel` makes the future ready at once, so a timer of the runtime that cancels it is the async
      timeout. Dropping the future does not cancel the request.
    * `system::shutdown` makes the pending futures ready with `Error::ShutDown`.
* **\[DXFR-82]\[Rust]** Subscriptions can be consumed as async streams of owned events.
    * `DXFeedSubscription::into_stream` and `DXFeedTimeSeriesSubscription::into_stream` turn a subscription into an
      `EventStream`. Its buffer drops and counts the oldest events when it is full; `into_stream_with` takes
      `StreamOptions::bounded` with another capacity or `StreamOptions::unbounded`.
    * The stream ends when it or its subscription is closed, when all its endpoints are closed and on
      `system::shutdown`.
    * The new cargo feature `stream` implements `futures_core::Stream` for the streams; without it they have their own
      `next` and `poll_next`.
* **\[DXFR-83]\[Rust]** The crate docs index common tasks and give examples of subscriptions, symbols, promises, the
  transaction models and the main event types; the crate docs and the README have an Async section.
* **\[DXFR-84]\[Rust]** Event streams can take their events from an event queue.
    * With `StreamOptions::event_queue`, the events stay in the SDK until a task waits for them, so the SDK conflates
      the lasting events (the last quote of each symbol) while the consumer lags; `dropped()` counts what the SDK lost.
    * An endpoint that awaits its termination (`close_and_await_termination`) does not wait for the consumer: the
      stream takes what the queue holds.
* **\[DXFR-85]\[Rust]** The transactional models and the order books can be consumed as async streams.
    * `build_stream` of the builders of `IndexedTxModel` and `TimeSeriesTxModel` makes a `ModelStream` of
      `Transaction`s, one per transaction or snapshot.
    * `build_stream` of `MarketDepthModelBuilder` and `OrderBookModel::into_stream` make a `ModelStream` of
      `BookSides`, the whole book after a change.
    * A model stream never splits an item: when its consumer lags, a snapshot drops the buffered transactions of its
      source and a book replaces the buffered book; otherwise the buffer grows. It ends as an event stream does.
* **\[DXFR-86]\[Rust]** A shared event queue can be consumed as an async stream.
    * `SharedEventQueue::into_stream` makes a `TaggedEventStream` of `(tag, Event)`: the events of all the
      subscriptions attached to the queue, taken only while a task waits. The work of the executor of the queue
      (models, the collector, promise handlers) runs in those polls.
    * The stream does not own the subscriptions. Closing an endpoint does not end it, as its subscriptions may come
      from any endpoint: it ends when it or its queue is closed and on `system::shutdown`.

### For integrators

* Depend on `dxfeed-graal = "0.4"`. The crates still use dxFeed Graal Native SDK 3.16.0: `dxfeed-graal-sys` is
  `0.4.0+sdk.3.16.0` and its bindings do not change.

## v0.3.0

* **\[DXFR-80]\[Rust]** Migrated to dxFeed Graal Native SDK v3.16.0.
    * A handler of `logging::set_handler` works with `logging::set_log_level` at `Trace` and `All`: it gets the Java
      level `FINER` as `Trace` and `CONFIG` as `Debug`. Before, a call that logged at `FINER`, such as
      `DXEndpoint::connect`, failed with a `NullPointerException` while a handler was set.
    * The SDK deprecates `dxfg_v4_DXEndpoint_getInstanceWithRole`, which creates a new endpoint on every call, and
      drops it in SDK 4.0.0. `DXEndpoint::get_instance_with_role` does not call it: it returns the default endpoint of
      the SDK for `Role::Feed` and keeps one endpoint per other role, created with
      `dxfg_v4_DXEndpoint_createWithRole`.
    * `dxfg_v4_DXEndpoint_Builder_withProperties` of the SDK now closes the file it reads.
      `DXEndpointBuilder::with_properties` sets the properties one by one and does not use it.
    * The bindings change only in their doc comments.

### For integrators

* Depend on `dxfeed-graal = "0.3"`; `dxfeed-graal-sys` is `0.3.0+sdk.3.16.0`.

## v0.2.1

* **\[DXFR-79]\[Rust]** Migrated to dxFeed Graal Native SDK v3.15.0, built with GraalVM 25.5 (JDK 25.0.5). The API
  is the same as in 0.2.0.
    * The SDK trusts the root CAs of JDK 25.0.5 unless `javax.net.ssl.trustStore` is set: it no longer trusts the
      eMudhra and Comodo roots that this JDK removes and rejects the blocked eMudhra TLS CAs G3B. The macOS x86-64
      library is still built with JDK 25.0.1, with the trust store of GraalVM 25.5 but without the distrust rules that
      later JDKs implement in code (the Chunghwa ePKI Root CA).
    * The headers are those of SDK 3.14.0, so the bindings do not change.
    * A handler of `logging::set_handler` still cannot take the levels `Trace` and `All`.

### For integrators

* A connection to a server whose certificate chains up to one of the removed roots now fails the TLS handshake.
  `dxfeed-graal-sys` is `0.2.1+sdk.3.15.0`.

## v0.2.0

* **\[DXFR-74]\[Rust]** The published manifests drop `license-file` next to the SPDX license, the packages of
  `dxfeed-graal` and `dxfeed-graal-sys` include their tests, and docs.rs documents all five supported targets.
* **\[DXFR-75]\[Rust]** Migrated to dxFeed Graal Native SDK v3.14.0.
    * The SDK sets its root logger to the more verbose of the levels of `logging::set_log_level` (`INFO` by default)
      and `set_err_level`, so the messages below it are not created.
    * Closing a live connection of instrument profiles ends its thread with the next data or the read timeout;
      before, the end of the process could wait for it.
    * macOS x86-64: the SDK installs no-op handlers of `SIGPIPE` and `SIGXFSZ`, as on the other platforms.
    * The feature names `system::feature::MESSAGE_CONNECTORS` and `CONNECTION_ERRORS` are new.
* **\[DXFR-76]\[Rust]** `DXEndpoint::get_connectors` returns the message connectors of an endpoint. A
  `MessageConnector` gives its name, kind, masked address, current addresses, state, the active flag, the counts of
  open and closed connections and the bytes and data records read and written (`MessageConnectorStatistics`).
* **\[DXFR-77]\[Rust]** Experimental: with the `experimental` feature, `DXEndpoint::add_message_connector_listener`
  calls a closure on each change of a connector, and `MessageConnector::get_last_error` and
  `DXEndpoint::get_last_connection_error` return the last connection error (`ConnectionError`: time, masked address,
  `ConnectionErrorCategory`, the dropped flag, the class of the Java exception, the message and the count of errors).

### For integrators

* Depend on `dxfeed-graal = "0.2"`; `dxfeed-graal-sys` is `0.2.0+sdk.3.14.0`.
* A handler of `logging::set_handler` cannot take the levels `Trace` and `All` in SDK 3.14.0: use `Debug` or above
  with a handler.

## v0.1.1

* **\[DXFR-71]\[Rust]** `dxfeed-graal-sys`, `dxfeed-graal` and `dxfeed-graal-build` are published on crates.io, with
  their documentation on docs.rs. The version of `dxfeed-graal-sys` names the SDK in its build metadata
  (`0.1.1+sdk.3.13.0`).
* **\[DXFR-72]\[Rust]** The build script of `dxfeed-graal-sys` retries the SDK download after a timeout, a failed
  connection and an HTTP 429 or 5xx response, three attempts in all; other failures and a checksum mismatch still
  fail at once.

### For integrators

* Depend on `dxfeed-graal = "0.1"` from crates.io instead of a path or Git.

## v0.1.0

* The first release of the dxFeed Graal Rust API, on dxFeed Graal Native SDK v3.13.0.
    * Crates: `dxfeed-graal-sys` (raw bindings; its build script downloads, verifies and links the SDK),
      `dxfeed-graal` (the safe API) and `dxfeed-graal-build` (deploys the SDK library next to an application's
      executables). The crates are not published on crates.io yet; depend on them by path or by Git.
    * API: the dxFeed Java API 3.356 wherever the SDK exports it: endpoints of all roles, feeds, subscriptions
      (including time-series and indexed), listeners as closures, last events and promises, publishing, all event
      types (market, candle, option sale, order book, text and configuration messages, series, Greeks, ...), models
      (order book, indexed tx and time-series tx), instrument profiles and their collector and connection, option
      chains, schedules, on-demand replay, ORCS, system properties, logging and error handling. The experimental
      members of the SDK are behind the `experimental` feature. Events print as Java prints them.
    * Tools: one `Tools` binary with Connect, Dump, PerfTest, LatencyTest, Qds and Help, with the arguments, help
      screens and output of the C++ and .NET tools.
    * Samples: the samples of the Java API, with the names and groups of the C++ samples.
    * Releases: Tools and Samples archives for Linux x86-64 and arm64 (glibc 2.28 and newer), Windows x86-64 and macOS
      x86-64 and arm64, with SHA-256 checksums.
    * Platforms: Rust 1.88 or newer. CI checks Linux x86-64 and arm64, Windows x86-64 and macOS x86-64 and arm64.
