<picture>
 <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/dxFeed/dxfeed-graal-rust-api/main/docs/images/logo_dark.svg">
 <img alt="dxFeed" src="https://raw.githubusercontent.com/dxFeed/dxfeed-graal-rust-api/main/docs/images/logo_light.svg">
</picture>

This package provides access to [dxFeed market data](https://dxfeed.com/market-data/).
The library is built as a language-specific wrapper over
the [dxFeed Graal Native](https://github.com/dxFeed/dxfeed-graal-native-sdk) library,
which was compiled with [GraalVM Native Image](https://www.graalvm.org/latest/reference-manual/native-image/)
and [dxFeed Java API](https://docs.dxfeed.com/dxfeed/api/overview-summary.html) (our flagship API).

[![Build](https://github.com/dxFeed/dxfeed-graal-rust-api/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/dxFeed/dxfeed-graal-rust-api/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/dxFeed/dxfeed-graal-rust-api?include_prereleases)](https://github.com/dxFeed/dxfeed-graal-rust-api/releases)
[![Crates.io](https://img.shields.io/crates/v/dxfeed-graal)](https://crates.io/crates/dxfeed-graal)
[![docs.rs](https://img.shields.io/docsrs/dxfeed-graal)](https://docs.rs/dxfeed-graal)
![Graal Native SDK](https://img.shields.io/badge/Graal%20Native%20SDK-v3.21.2-yellow)
![Platform](https://img.shields.io/badge/platform-win--x64%20%7C%20linux--x64%20%7C%20linux--aarch64%20%7C%20osx--x64%20%7C%20osx--aarch64-lightgrey)
![Rust](https://img.shields.io/badge/Rust-1.88%2B-blueviolet)
[![License](https://img.shields.io/badge/license-MPL--2.0-orange)][LICENSE]

## Table of Contents

- [Overview](#overview)
  * [Implementation Details](#implementation-details)
- [Documentation](#documentation)
- [Requirements](#requirements)
  * [Rust](#rust)
  * [Windows](#windows)
  * [Linux](#linux)
  * [macOS](#macos)
- [Installation](#installation)
  * [Getting the SDK](#getting-the-sdk)
  * [SDK Variants](#sdk-variants)
  * [Running and Deployment](#running-and-deployment)
- [Usage](#usage)
  * [How to connect to QD endpoint](#how-to-connect-to-qd-endpoint)
  * [How to connect to dxLink](#how-to-connect-to-dxlink)
  * [Message Connectors](#message-connectors)
  * [Login Handlers](#login-handlers)
  * [Secrets in Texts](#secrets-in-texts)
  * [QTP Writer](#qtp-writer)
  * [System Properties](#system-properties)
  * [Threads and Listeners](#threads-and-listeners)
  * [Async](#async)
  * [Performance](#performance)
  * [Closing and Exit](#closing-and-exit)
- [Tools](#tools)
  * [NetTest](#nettest)
- [Samples](#samples)
- [Stability](#stability)
- [Current State](#current-state)
- [How To Develop][HOW_TO_DEVELOP.md]
- [How To Release][HOW_TO_RELEASE.md], [Release Notes][ReleaseNotes.md]
- [Security Policy][SECURITY.md]
- [License][LICENSE]

## Overview

dxFeed Graal Rust API lets Rust applications receive and publish dxFeed market data with a safe, idiomatic API:
owned handles released on drop, `Result` errors that carry Java exceptions, and closures as event listeners.
The names follow the [dxFeed Java API](https://docs.dxfeed.com/dxfeed/api/overview-summary.html): `DXEndpoint`,
`DXFeed`, `DXFeedSubscription` and `DXPublisher`, with methods in snake case (`add_event_listener`,
`close_and_await_termination`) including the getters (`get_feed`, `get_publisher`). Events print as Java prints them.

| Crate | Purpose |
|---|---|
| `dxfeed-graal-sys` | Raw FFI bindings to the SDK; the build script gets and links it |
| `dxfeed-graal` | Safe API: endpoints, feeds, subscriptions, listeners, events, publishing |
| `dxfeed-graal-build` | Build-script helper that deploys the SDK library next to the application's executables |

### Implementation Details

We use [GraalVM Native Image](https://www.graalvm.org/latest/reference-manual/native-image/) technology and specially
written code that *wraps* Java methods into native ones
to get dynamically linked libraries for different platforms (Linux, macOS, and Windows) based on
the [latest Java API package](https://dxfeed.jfrog.io/artifactory/maven-open/com/devexperts/qd/dxfeed-api/).

Then, the resulting dynamic link library (dxFeed Graal-native) is used through
C [ABI](https://en.wikipedia.org/wiki/Application_binary_interface) (application binary interface), its `dxfg_v4_`
functions, and we write programming interfaces that describe our business model (similar to Java API).

As a result, the API has the features of the Java API. Events are converted between Rust and Java, which costs time:
publishing in particular is slower than with the Java API, 1.2 against 3.5 million trades per second from one thread
on a laptop in November 2026 (see [Performance](#performance)).
Regardless of the language, writing the final application logic using API calls will be very similar (only the syntax
will be amended, *"best practices"*, specific language restrictions).

## Documentation

Find useful information in our self-service dxFeed Knowledge Base or Rust API documentation:

- dxFeed Graal Rust API documentation: `cargo doc --open -p dxfeed-graal` (`--all-features` adds the
  [experimental tier](#getting-the-sdk)); [How-to examples](https://docs.rs/dxfeed-graal/latest/dxfeed_graal/#how-to)
  on docs.rs
- [dxFeed Knowledge Base](https://kb.dxfeed.com/index.html?lang=en)
  * [Getting Started](https://kb.dxfeed.com/en/getting-started.html)
  * [Troubleshooting](https://kb.dxfeed.com/en/troubleshooting-guidelines.html)
  * [Market Events](https://kb.dxfeed.com/en/data-model/dxfeed-api-market-events.html)
  * [Event Delivery contracts](https://kb.dxfeed.com/en/data-model/model-of-event-publishing.html#event-delivery-contracts)
  * [dxFeed API Event classes](https://kb.dxfeed.com/en/data-model/model-of-event-publishing.html#dxfeed-api-event-classes)
  * [Exchange Codes](https://kb.dxfeed.com/en/data-model/exchange-codes.html)
  * [Order Sources](https://kb.dxfeed.com/en/data-model/qd-model-of-market-events.html#order-x)
  * [Order Book reconstruction](https://kb.dxfeed.com/en/data-model/dxfeed-order-book/order-book-reconstruction.html)
  * [Symbology Guide](https://kb.dxfeed.com/en/data-model/symbology-guide.html)

## Requirements

### Rust

Rust 1.88 or newer, with one of the 64-bit targets `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`,
`aarch64-unknown-linux-gnu`, `x86_64-apple-darwin` and `aarch64-apple-darwin`.

### Windows

Only x64 versions are supported.

| OS                                    | Version        | Architectures |
|---------------------------------------|----------------|---------------|
| [Windows][Windows-client]             | 8, 8.1         | x64           |
| [Windows 10][Windows-client]          | Version 1607+  | x64           |
| [Windows 11][Windows-client]          | Version 22000+ | x64           |
| [Windows Server][Windows-Server]      | 2012+          | x64           |
| [Windows Server Core][Windows-Server] | 2012+          | x64           |
| [Nano Server][Nano-Server]            | Version 1809+  | x64           |

#### Requirements

* [Visual C++ Redistributable for Visual Studio 2015][vc_redist] or newer (`VCRUNTIME140.dll`, `VCRUNTIME140_1.dll`)

[Windows-client]: https://www.microsoft.com/windows/

[Windows-Server]: https://learn.microsoft.com/windows-server/

[Nano-Server]: https://learn.microsoft.com/windows-server/get-started/getting-started-with-nano-server

[vc_redist]: https://aka.ms/vs/17/release/vc_redist.x64.exe

### Linux

x64 and aarch64 (arm64) versions are supported.

#### Libc compatibility

- [glibc]: 2.17+ (from Oracle Linux 7)
- [musl]: not supported

#### Libpthread and libz compatibility

The SDK library needs `libpthread.so.0` and `libz.so.1`.

[glibc]: https://www.gnu.org/software/libc/

[musl]: https://musl.libc.org/

### macOS

| OS             | Version | Architectures |
|----------------|---------|---------------|
| [macOS] | 10.15+  | x64           |
| [macOS] | 11+     | Arm64         |

macOS x64 is deprecated: the next minor version of the SDK, 3.22.0, no longer has it.

[macOS]: https://support.apple.com/macos

## Installation

Add the crate from [crates.io](https://crates.io/crates/dxfeed-graal):

```toml
[dependencies]
dxfeed-graal = "2"
```

The API is documented on [docs.rs](https://docs.rs/dxfeed-graal). `dxfeed-graal-build` deploys the SDK library next to
the executables of an application (see [Running and Deployment](#running-and-deployment)).

### Getting the SDK

The build script of `dxfeed-graal-sys` gets SDK 3.21.2 in one of these ways:

- `DXFEED_GRAAL_SDK_DIR` names an unpacked SDK archive (`graal-native-sdk-<version>-<platform>.zip` from the
  [release](https://github.com/dxFeed/dxfeed-graal-native-sdk/releases/tag/v3.21.2)). Use it for offline builds. Its
  headers are checked (see below); its library is used as it is.
- Otherwise the default feature `download` fetches that archive from GitHub over HTTPS and checks its pinned SHA-256.
  The download honours the `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY` environment variables and the
  operating system's certificate store. A timeout, a failed connection or an HTTP 429 or 5xx response is retried, three
  attempts in all. The build unpacks the copy of the archive whose digest it has checked, and fails if the archive has
  more than 4096 entries or unpacks to more than 1 GiB.
- `DXFEED_GRAAL_SDK_CACHE_DIR`, an absolute path, keeps the downloaded archive in that directory, so a clean build or
  another target directory reuses it instead of downloading up to 38 MB again. The archive's SHA-256 is checked on every
  reuse; one that does not match is downloaded again with a warning. Without the variable nothing is written outside
  the build directory.
- `DXFEED_GRAAL_SDK_SHA256` replaces the pinned SHA-256 of the archive, with a build warning. It is meant only for
  testing the digest check.
- To build without the HTTP, TLS and archive crates of the download, turn the default features off:
  `dxfeed-graal = { version = "2", default-features = false }`. Such a build needs `DXFEED_GRAAL_SDK_DIR` and fails
  without it.
- `DXFEED_GRAAL_SDK_VARIANT` selects the variant of the archive (see [SDK Variants](#sdk-variants)).

The build fails if the SDK headers differ from those the committed bindings were generated from.
`system::get_version()` returns the version of the loaded SDK library, `system::is_feature_supported` tells whether it
has an optional feature (the `system::feature` names), and `system::get_advanced_revision()` the revision of its
experimental functions, which matches `system::ADVANCED_REVISION` for the library this crate was built for. With
the cargo feature `experimental`, the isolate does not start with a library of another advanced revision, such as one
of another SDK release from `DXFEED_GRAAL_SDK_DIR` or the loader path: every call returns `Error::LibraryMismatch`
with the version and the revision of the library. Without the feature, the crate calls only stable functions, which
do not depend on the revision.
The cargo feature `experimental`, off by default, adds the wrappers of the experimental tier of the SDK: the feed
filters (`feed_filter`), the ready signal of the event queues (`set_ready_signal`) and the event peek of the time
series transaction models (`with_event_peek`), the connector listener and the connection errors (see
[Message Connectors](#message-connectors)) and the QTP writer (`qtp`). They may change in a minor release of the SDK.
The cargo feature `stream`, off by default, implements the `futures_core::Stream` trait for the event streams (see
[Async](#async)).
On docs.rs (`DOCS_RS` set) nothing is downloaded or linked.

### SDK Variants

The releases of the SDK have, besides the regular archives of GraalVM Community Edition, variants built by Oracle
GraalVM; all are built at the `-O3` optimization level. The `DXFEED_GRAAL_SDK_VARIANT` environment variable of the build
selects the archive that the build script downloads:

| Value              | Archive                                               | Targets                                                                                       |
|--------------------|-------------------------------------------------------|-----------------------------------------------------------------------------------------------|
| `ce` (the default) | `graal-native-sdk-<version>-<platform>.zip`           | all                                                                                           |
| `oracle`           | `graal-native-sdk-<version>-<platform>-oracle.zip`    | `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `aarch64-apple-darwin` |
| `oracle-g1`        | `graal-native-sdk-<version>-<platform>-oracle-g1.zip` | `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `aarch64-apple-darwin`                 |

```powershell
$env:DXFEED_GRAAL_SDK_VARIANT = "oracle"
cargo build --release
```

- The library of the regular archive is about 94 MB, except on macOS x64 (66 MB). The `compact` archive of the release
  is the same build at `-O2`, slower and about 55 MB: unpack it and name it in `DXFEED_GRAAL_SDK_DIR`.
- Each archive is checked against its pinned SHA-256. An unknown value, or a variant without an archive for the
  target, fails the build. A change of the variable makes the build script run again.
- `DXFEED_GRAAL_SDK_DIR` gives the SDK itself, of any variant: a known variant is ignored then, with a warning; an
  unknown value still fails the build.
- `dxfeed_graal_sys::SDK_VARIANT` is the variant the crate links (`custom` for `DXFEED_GRAAL_SDK_DIR`);
  `system::get_build_info` tells the runtime of the loaded library: `build_info::VENDOR` starts with `Oracle GraalVM`
  for both Oracle variants, and `build_info::GC` names the G1 GC for `oracle-g1`.
- With `oracle-g1`, a wrong heap size among the isolate arguments (`system::set_isolate_arguments`), such as
  `-Xmx64q`, ends the process with the message of the SDK instead of failing the creation of the isolate. The garbage
  collection values of `system::get_runtime_statistics()` are `None` on G1. A process has one isolate of the SDK, as
  the Rust API always creates.
- A process loads one SDK library: do not mix executables or libraries built with different variants.
- The variants are built by Oracle GraalVM, which is distributed under the
  [GraalVM Free Terms and Conditions](https://www.oracle.com/downloads/licenses/graal-free-license.html); check that
  they suit your use before you redistribute the library. The release archives of the Tools and Samples have the `ce`
  SDK.

### Running and Deployment

`cargo run` and `cargo test` find the SDK library on their own. An executable started outside cargo needs the library
(`DxFeedGraalNativeSdk.dll`, `libDxFeedGraalNativeSdk.so` or `libDxFeedGraalNativeSdk.dylib`) next to it. The
`dxfeed-graal-build` crate puts it there from the application's build script:

```toml
[dependencies]
dxfeed-graal = { path = "../dxfeed-graal-rust-api/dxfeed-graal" }

[build-dependencies]
dxfeed-graal-build = { path = "../dxfeed-graal-rust-api/dxfeed-graal-build" }
```

```rust,ignore
// build.rs
fn main() {
    dxfeed_graal_build::deploy().unwrap();
}
```

`deploy()` copies the library into the profile directory (`target/debug`, `target/release`, or
`target/<triple>/<profile>` when cross-compiling), where cargo puts the executables, and skips the copy when the
library has not changed. On Linux and macOS it also sets the executables' rpath to their own directory
(`$ORIGIN`, `@loader_path`), so they find the library without `LD_LIBRARY_PATH`. To ship the application, copy the
executable together with the library. Cargo examples and tests are not covered; they run through cargo.

For another layout, or when `build.build-dir` moves build scripts out of the target directory, call
`dxfeed_graal_build::library_path()` and copy the library yourself.
The [samples] deploy the library this way (see [`samples/build.rs`][samples/build.rs]), and
`cargo run -p xtask -- check-deploy` checks that one of them runs from a directory holding only the executable and the
library.

## Usage

Short examples of the common tasks (subscriptions, indexed, wildcard and candle symbols, promises, models, reading
events) are in the [How-to section](https://docs.rs/dxfeed-graal/latest/dxfeed_graal/#how-to) of the API
documentation (`cargo doc --open -p dxfeed-graal` for the version you build); the [samples](#samples) are complete
programs.

### How to connect to QD endpoint

```rust
use dxfeed_graal::DXEndpoint;
use dxfeed_graal::event::Quote;

fn main() -> dxfeed_graal::Result<()> {
    // For token-based authorization, use the following address format:
    // "demo.dxfeed.com:7300[login=entitle:token]"
    let endpoint = DXEndpoint::new_builder()
        .with_property("dxfeed.address", "demo.dxfeed.com:7300")
        .build()?;

    // Another way to connect the endpoint.
    // let endpoint = DXEndpoint::create()?.connect("demo.dxfeed.com:7300")?;

    let subscription = endpoint.get_feed().create_subscription::<Quote>()?;

    subscription.add_event_listener(|quotes| {
        for quote in quotes {
            println!("{quote}");
        }
    })?;

    subscription.add_symbols(["AAPL"])?;

    std::io::stdin().read_line(&mut String::new()).ok();
    endpoint.close_and_await_termination()
}
```

<details>
<summary>Output</summary>
<br>

```
I 261106 172639.536 [main] QDFactory - Using QDS-3.360, (C) Devexperts
I 261106 172639.563 [main] QDFactory - Using scheme com.dxfeed.api.impl.DXFeedScheme go8987E5IGeW5VXljAoRTRCGnzWjp70qVAWB5H3RCwI
I 261106 172639.606 [main] MARS - Started JVM self-monitoring
I 261106 172639.636 [main] MonitoredQDEndpoint - qdrst with collectors [Ticker, Stream, History]
...
Quote{AAPL, eventTime=0, time=20261106-172638.000, timeNanoPart=0, sequence=0, bidTime=20261106-172638.000, bidExchange=P, bidPrice=340.43, bidSize=120.0, askTime=20261106-172638.000, askExchange=Q, askPrice=340.95, askSize=160.0}
Quote{AAPL, eventTime=0, time=20261106-172640.000, timeNanoPart=0, sequence=0, bidTime=20261106-172638.000, bidExchange=P, bidPrice=340.43, bidSize=120.0, askTime=20261106-172640.000, askExchange=P, askPrice=340.95, askSize=80.0}
Quote{AAPL, eventTime=0, time=20261106-172640.000, timeNanoPart=0, sequence=0, bidTime=20261106-172640.000, bidExchange=P, bidPrice=340.52, bidSize=40.0, askTime=20261106-172640.000, askExchange=P, askPrice=340.95, askSize=80.0}
```

</details>

- A subscription to one event type, `create_subscription::<Quote>()`, gives its listener `&QuoteRef` values; a
  subscription to several, `create_subscription_with_types(&[EventType::Quote, EventType::Trade])`, gives `EventRef`
  values to match.
- Calls chain as in Java: a feed or a subscription taken from a chain keeps its endpoint open, e.g.
  `let feed = DXEndpoint::create()?.connect("demo.dxfeed.com:7300")?.get_feed();`.
- The last event of a lasting type (Quote, Profile, Summary, Greeks, Candle, Trade and others) comes from the local
  cache of the feed with `get_last_event_if_subscribed::<Quote>("AAPL")` (`None` without a subscription) and
  `get_last_event(&quote)`, or from the uplink with `get_last_event_promise::<Quote>("AAPL")?.wait(timeout)`. A wait
  that times out returns `Error::Timeout` and cancels the request; dropping a promise does not cancel it, as in Java.
- `DXFeed::get_instance()` and `DXEndpoint::get_instance()` return the default feed and endpoint of the process,
  configured on first use by the `dxfeed.properties` file and the system properties.

### How to connect to dxLink

```rust
use dxfeed_graal::event::Quote;
use dxfeed_graal::{DXEndpoint, system};

fn main() -> dxfeed_graal::Result<()> {
    // Enable the experimental feature.
    system::set_property("dxfeed.experimental.dxlink.enable", "true")?;
    // Set the scheme for dxLink.
    system::set_property("scheme", "ext:opt:sysprops,resource:dxlink.xml")?;

    // For token-based authorization, use the following address format:
    // "dxlink:wss://demo.dxfeed.com/market-data/dxlink-ws[login=dxlink:token]"
    // or a login handler, which renews the token (see Login Handlers).
    let endpoint = DXEndpoint::new_builder()
        .with_property("dxfeed.address", "dxlink:wss://demo.dxfeed.com/market-data/dxlink-ws")
        .build()?;

    let subscription = endpoint.get_feed().create_subscription::<Quote>()?;

    subscription.add_event_listener(|quotes| {
        for quote in quotes {
            println!("{quote}");
        }
    })?;

    subscription.add_symbols(["AAPL"])?;

    std::io::stdin().read_line(&mut String::new()).ok();
    endpoint.close_and_await_termination()
}
```

To familiarize with the dxLink protocol, please click
[here](https://demo.dxfeed.com/market-data/dxlink-ws/debug/#/protocol).

### Message Connectors

An endpoint has one message connector per address it is connected to, such as two for `(host1:7300)(host2:7300)`.
`DXEndpoint::get_connectors` lists them; each `MessageConnector` gives its name, kind, address with the credentials
masked, the addresses connected now, its state, the open and closed connections, and the bytes and data records read
and written:

```rust
use dxfeed_graal::DXEndpoint;

fn main() -> dxfeed_graal::Result<()> {
    let endpoint = DXEndpoint::create()?;
    endpoint.connect("demo.dxfeed.com:7300")?;
    std::thread::sleep(std::time::Duration::from_secs(5));
    for connector in endpoint.get_connectors()? {
        let statistics = connector.get_statistics()?;
        println!(
            "{} {} {} {:?}: {} bytes, {} data records read",
            connector.get_name()?,
            connector.get_address()?,
            connector.get_state()?,
            connector.get_current_addresses()?,
            statistics.read_bytes,
            statistics.read_data_records
        );
    }
    endpoint.close_and_await_termination()
}
```

A connector is a live view: each getter reads it anew, and it answers after a connect to another address replaced it
or its endpoint was closed, as `DISCONNECTED`. It does not keep its endpoint open.

A connector can be controlled apart from the others of its endpoint: `stop`, `stop_and_wait`, `start`, `restart`,
`reconnect`, `get_reconnect_delay` and `set_reconnect_delay`. A connector stopped this way stays in the list of its
endpoint and starts again only through its own methods, not by `DXEndpoint::reconnect` or a connect to the same
address:

```rust
use dxfeed_graal::DXEndpoint;

fn main() -> dxfeed_graal::Result<()> {
    let endpoint = DXEndpoint::create()?;
    endpoint.connect("(demo.dxfeed.com:7300)(127.0.0.1:7400)")?;
    for connector in endpoint.get_connectors()? {
        if connector.get_address()?.starts_with("127.0.0.1") {
            connector.stop()?; // the other connector goes on
        }
    }
    endpoint.close_and_await_termination()
}
```

With the cargo feature `experimental`, `DXEndpoint::add_message_connector_listener` calls a closure with a connector
after its state changes, and `MessageConnector::get_last_error` and `DXEndpoint::get_last_connection_error` return the
last failed connect or dropped connection: its time, category (`CONNECT_FAILED`, `HEARTBEAT_TIMEOUT` and others),
exception and message. The SDK calls all connector listeners on one thread of its own, so return quickly:

```rust
use dxfeed_graal::DXEndpoint;

fn main() -> dxfeed_graal::Result<()> {
    let endpoint = DXEndpoint::create()?;
    endpoint.add_message_connector_listener(|connector| {
        if let (Ok(address), Ok(state)) = (connector.get_address(), connector.get_state()) {
            println!("{address}: {state}");
        }
        if let Ok(Some(error)) = connector.get_last_error() {
            println!("last error: {} {:?}", error.category, error.message);
        }
    })?;
    endpoint.connect("demo.dxfeed.com:7300")?;
    std::io::stdin().read_line(&mut String::new()).ok();
    endpoint.close_and_await_termination()
}
```

### Login Handlers

A `LoginHandler` supplies the tokens of the connections from a closure and renews them without a restart, instead of a
fixed token in the address (`[login=entitle:<token>]`). An address selects the handler with `[login=callback:<name>]`,
which `LoginHandler::address` appends; QTP addresses and `dxlink:` addresses alike.

The handler keeps a current token: the initial one, the last one given to `set_token`, or the token of the last
answered request. A new connection and a login request of the server send it without calling the closure. The
closure gets a `LoginRequest` when there is no current token or the server rejected it, and answers with `complete` or
`fail`, at once or later from another thread; dropping a request without an answer fails it. The closure runs on the
thread that reads the connection, so it must not block: fetch a token from an identity provider on another thread.

```rust
use std::sync::mpsc;

use dxfeed_graal::{AuthToken, DXEndpoint, LoginHandler};

/// Stands for an HTTP request to an identity provider.
fn fetch_token() -> dxfeed_graal::Result<AuthToken> {
    AuthToken::create_bearer_token("<token>")
}

fn main() -> dxfeed_graal::Result<()> {
    let (requests, received) = mpsc::channel();
    // No initial token: the first login request of the server calls the closure, which must not block.
    let handler = LoginHandler::new(None, move |request, reason| {
        println!("login requested: {reason}");
        let _ = requests.send(request);
    })?;
    std::thread::spawn(move || {
        for request in received {
            let _ = match fetch_token() {
                Ok(token) => request.complete(&token),
                Err(error) => request.fail(&error.to_string()),
            };
        }
    });

    let endpoint = DXEndpoint::create()?;
    endpoint.connect(&handler.address("demo.example.com:7300"))?;
    std::thread::sleep(std::time::Duration::from_secs(60));
    // Before the token expires: the next connection sends the new one; reconnect switches at once.
    handler.set_token(Some(&fetch_token()?))?;
    endpoint.reconnect()?;
    std::io::stdin().read_line(&mut String::new()).ok();
    endpoint.close_and_await_termination()
}
```

A failed request leaves its connection without data until the server closes it (after its authentication timeout,
5 minutes by default) or the application sets a token and calls `reconnect`. A dxLink server asks for a login on every
connection and cannot tell whether it rejected the token, so the closure answers with the current token only when that
token is known to be valid. Dropping the handler clears its token, frees its name, fails its pending requests and drops
the closure (in the background when it is dropped from a callback of the SDK): a connection that used it fails to log
in when it connects again.

The [LoginHandlerSample][samples/API/LoginHandlerSample/main.rs] shows the whole cycle offline, against a local
publisher that requires a login and rotates its password. It takes a token from the environment variable `AUTH_TOKEN`:
a token on the command line is visible to the other processes and stays in the shell history.

### Secrets in Texts

The crate masks the logins, passwords and tokens in the texts it takes from the SDK: the message and the stack trace of
a `JavaException` (and so the text of an `Error`), the errors that `ErrorManager` reports and its default handler
prints, the records that a [logging](https://docs.rs/dxfeed-graal/latest/dxfeed_graal/logging/) handler gets, the
connector addresses and the connection errors. `AuthToken` displays its scheme only, as `Basic ****`, unlike Java's
`toString`; its getters give the value. `redact::redact` masks a text of the application the same way:

```rust
use dxfeed_graal::redact::redact;

assert_eq!(redact("me:pass@host:7300[login=entitle:abc]"), "***@host:7300[login=***]");
```

The log that the SDK writes itself, to the console or to `log.file` when no logging handler is set, is not masked by
the crate: QD masks the user and the password of an address there, but it logs the token of the `entitle` scheme as it
is. A logging handler (`logging::set_handler`) gets that line masked.

### QTP Writer

With the cargo feature `experimental`, the module `qtp` writes QD records with native code of the SDK, without an
endpoint and without the isolate: into QD tapes, and to QD peers over the network. The records and fields are those of
QD (`Quote`, `BidPrice`), not events: `QtpRecord::find` finds a record of the default dxFeed scheme, `QtpRecord::fields`
lists its fields with their serial types, and a `QtpWriter` numbers the fields of a record with `find_fields`.

```rust
use dxfeed_graal::event::EventFlags;
use dxfeed_graal::qtp::{QtpRecord, QtpWriter};

fn main() -> dxfeed_graal::Result<()> {
    let quote = QtpRecord::find("Quote").expect("the scheme has Quote");
    // A tape, and a peer that connects to the port 7400.
    let mut writer = QtpWriter::open("(tape:quotes.qds[time=none])(:7400)")?;
    let fields = writer.find_fields(quote, &["BidPrice", "AskPrice"])?;
    writer.write_record(quote, "AAPL", EventFlags::empty(), 0, |writer| {
        writer.set_double(fields[0], 189.5)?;
        writer.set_double(fields[1], 189.52)
    })?;
    writer.end_batch()?;
    writer.close()?;
    Ok(())
}
```

- A record is written by calls (`begin_record`, the setters, `end_record`, and `end_batch` at the end of a batch) or in
  a batch (`write_batch` with `BatchRecord`s); the two ways make the same bytes and mix on a writer.
- A call that fails inside a record makes `end_record` drop that record and return its first error. `write_record`
  begins a record, runs the setters and ends it even after a failed setter. An error of a file is sticky, and `close`
  returns it.
- A tape has the same bytes that QD writes for the same records and batches (a compressed one has the same data), and
  reads back through a `file:` address.
  The options of the address choose the format, the times, the compression, a split into files by time and the files to
  keep: see the docs of `QtpWriter::open`.
- A network part connects to a peer (`host:port`) or listens for one (`:port`): a QD hub that accepts data from its
  publishers, or a dxFeed endpoint of the role `FEED`. It never makes a call wait or fail: it drops the records that it
  cannot send. `part_status` tells its state, port and counters, and `part_error` its last network error. The connection
  has no encryption and no login.
- `QtpScheme` describes records and fields other than those of the default scheme, for `QtpWriter::open_with_scheme`.

The [TapeWriterSample][samples/File/TapeWriterSample/main.rs] writes quotes to a tape both ways.

### System Properties

As in the C++ and .NET APIs, the system properties are set when the SDK starts: first from the
`dxfeed.system.properties` file in the current directory, or the file named by the `DXFEED_dxfeed.system.properties`
environment variable, and then from the `DXFEED_<property>` environment variables, which override the file. The file
holds `key=value` lines; `#` and `;` start comments, also after a value:

```properties
dxfeed.address=demo.dxfeed.com:7300
```

The same property as an environment variable, in a POSIX shell and in PowerShell:

```bash
env DXFEED_dxfeed.address=demo.dxfeed.com:7300 ./my-app
```

```powershell
${env:DXFEED_dxfeed.address} = "demo.dxfeed.com:7300"
```

`system::set_property("dxfeed.address", ...)` sets a property in code. Most properties take effect only when they are
set before the first endpoint is created.

The endpoints of every role take the defaults of their properties, such as `dxfeed.wildcard.enable`,
`dxfeed.aggregationPeriod` and `dxscheme.nanoTime`, from the system properties; `DXEndpointBuilder::with_property` sets
another value for one endpoint.

The system property `scheme` selects the data scheme of the process, which lists the records, their fields and the types
of the fields: `ext:dxfeed,<file>` puts an XML file of your own over the built-in scheme. It is read once, when the
first endpoint is created. The file is a path relative to the current directory or a URL; a missing or wrong file fails
the creation of the endpoint.

`system::set_isolate_arguments` passes options to the Graal isolate of the SDK when it starts, such as the heap size
(`-Xmx512m`) or the GC log (`-XX:+PrintGC`). `system::get_runtime_statistics()` reads the heap, the garbage
collections, the threads, the CPU time and the uptime of the isolate and its process.

A `tls+` address checks the certificate of the server against the root CAs of the JDK that builds the SDK. To trust
other roots, set `javax.net.ssl.trustStore` to a trust store file (and `javax.net.ssl.trustStorePassword`, if it has
one) before the first TLS connection.

### Threads and Listeners

- All types are `Send` and `Sync`. Threads are attached to the SDK on their first call and detached when they exit.
- A listener's closure runs on a thread of the endpoint's executor, its own threads by default or an `Executor`
  thread pool (`Executor::new_fixed_thread_pool`), or inside `ManualExecutor::process_all_pending`.
  The calls of one listener do not overlap. The events are valid during the call only: copy what you keep with
  `to_owned()`. A panic in a closure is caught and goes to `ErrorManager`, as the C++ API does; the listener stays
  active.
- Errors without a caller (panics of listeners, data the API cannot read, failed releases of native data on drop) go
  to `ErrorManager`: its default handler writes one line per error to stderr, `ErrorManager::set_handler` replaces it,
  and a journal keeps the last errors (`get_errors`, `get_last_error`). The handler runs on the thread of the error;
  for a listener, inside its call, so like the listener it must not wait for a thread that removes that listener.
- Add listeners before symbols.
- Removing a listener or dropping its subscription waits for its running calls (inside a callback it does not), and so
  does dropping the last owner of an endpoint with state listeners. So do not hold a lock that a closure takes while
  doing that from another thread.

### Async

The API works in async code on any executor (tokio, async-std, smol or another) and depends on no runtime:

- `Promise` and `AnyOf` implement `IntoFuture`, so a request is awaited:

  ```rust
  let quote = feed.get_last_event_promise::<Quote>("AAPL")?.await?;
  ```

- The requests that block a thread for a network round trip have `_async` variants that return a `RequestFuture`:
  those of the history service and of `PriceLevelService`, and the reads of an address by `InstrumentProfileReader`
  that copy the profiles.
- A subscription, a `SharedEventQueue` and the models turn into streams of owned events, transactions and books:

  ```rust
  let mut quotes = feed.create_subscription::<Quote>()?.into_stream()?;
  quotes.subscription().add_symbols(["AAPL", "IBM"])?;
  while let Some(quote) = quotes.next().await {
      println!("{quote}");
  }
  ```

- With the cargo feature `stream`, the streams implement `futures_core::Stream`, for the `StreamExt` of `futures` or
  `tokio-stream`.

[Async](https://docs.rs/dxfeed-graal/latest/dxfeed_graal/#async) in the crate documentation describes
timeouts and cancellation, and what a stream does when its consumer lags and when it ends; it leads to the types with
their examples.

### Performance

[Performance](https://docs.rs/dxfeed-graal/latest/dxfeed_graal/#performance) in the crate documentation has
measurements and advice: the batch size of publishing, borrowed events against copies, a listener against an event
queue, the variants of the SDK. The [NetTest](#nettest) tool measures the throughput and the lag of your own setup.

### Closing and Exit

- `DXEndpoint::close_and_await_termination()` closes an endpoint and waits for the notifications already scheduled;
  `close()` does not wait. Dropping the last handle of an endpoint (the endpoint, its feed, its publisher or a
  subscription) closes it as well. Close the event queues of its subscriptions first: it waits while a queue holds
  events that no poll returned. A stream over an event queue needs no such care: it takes those events itself.
- The process may exit with open endpoints and running listeners: from the moment it starts exiting, listeners are no
  longer called and destructors no longer call the SDK.
- `system::shutdown()` is an advanced function with no counterpart in the other dxFeed APIs. It stops all listeners,
  waiting for the running calls, closes all endpoints of the process and ends the pending futures and the event
  streams. Afterwards
  nothing new can be created (`Error::ShutDown`), while existing values can still be closed and dropped. It cannot be
  called from a listener (`Error::InCallback`). While it runs, an endpoint on a `ManualExecutor` needs another thread
  calling `process_all_pending`.
- Only executables are supported: a Rust `cdylib` loaded as a DLL is not.

## Tools

[Tools][tools/src/main.rs] is a collection of utilities that allow you to subscribe to various market events for the
specified symbols. It is one binary, `Tools`, whose first argument names the tool; `Tools Help <tool>` describes the
arguments of a tool, and `Tools Help contents` lists the help articles, such as the address format and the tape
options:

- [x] [Connect][tools/src/connect.rs] connects to the specified address(es) and subscribes to the specified events
  with the specified symbol
- [x] [Diagnose][tools/src/diagnose.rs] checks the way to the data of an address step by step (DNS, a TCP connect to
  each IP address, the states and the connection errors of the endpoint, the events of each type and the last event
  per symbol) and prints a report with a verdict, which is also the exit code: 0 for DATA, 2 for PARTIAL DATA, 3 for
  CONNECTED, NO DATA, 4 for CANNOT CONNECT, 5 for CANNOT RESOLVE, 1 for an error. Logins, passwords and tokens are
  masked in the output and in the report file (`-o`); `--compare <address>` diagnoses a second address and compares
  the two. It needs the cargo feature `experimental`, which the release archives have
- [x] [Dump][tools/src/dump.rs] dumps all events received from address. This was designed to retrieve data from a
  file
- [x] [PerfTest][tools/src/perf_test.rs] connects to the specified address(es) and calculates performance counters
  (events per second, memory usage, CPU usage, etc.), with the heap and the garbage collections of the Graal isolate
- [x] [LatencyTest][tools/src/latency_test.rs] connects to the specified address(es) and calculates latency
- [x] [NetTest][tools/src/net_test.rs] publishes generated Trade, TimeAndSale or Quote events (`p`) or receives them and
  reports the end-to-end lag (`c`), printing the statistics lines of the QD tool NetTest, as the NetTest of the C API
  does; see [NetTest](#nettest) below
- [x] [Qds][tools/src/qds.rs] collection of tools ported from the Java qds-tools. `connect` with a tape and the
  stream or history contract (`Qds "connect <address> Quote AAPL -c stream -t quotes.txt"`) drops the oldest records it
  has not written yet when the tape falls behind, with only "records skipped" lines and a `Dropped:` counter in the
  log; a text tape falls behind much sooner than with the Java tools, so record a fast feed to a binary tape
- [x] [Help][tools/src/help.rs] shows the help screens of the tools and the help articles

Each [release](https://github.com/dxFeed/dxfeed-graal-rust-api/releases) has the Tools and Samples archives of every
platform (`dxFeedGraalRustApi-<version>-<arch>-<os>-Tools.zip|.tar.gz`), with the SDK library next to the executables
in `bin/`; the Linux ones need glibc 2.28 or newer. On macOS, remove the quarantine attribute of the downloaded files
first: `xattr -d -r com.apple.quarantine <unpacked folder>`.

Build and run it with cargo, or build it once and run `target/release/Tools`, which has the SDK library next to it
(see [Running and Deployment](#running-and-deployment)):

```shell
cargo run --release -p dxfeed-graal-tools -- Help contents
target/release/Tools Connect demo.dxfeed.com:7300 Quote AAPL,IBM
target/release/Tools Dump "file:quotes.txt[speed=max]" Quote -t quotes-copy.txt
target/release/Tools PerfTest demo.dxfeed.com:7300 Quote AAPL,IBM -p PerfTest.format=csv
target/release/Tools LatencyTest demo.dxfeed.com:7300 Quote,Trade AAPL,IBM --interval 5
target/release/Tools Qds "help connect"
cargo build --release -p dxfeed-graal-tools --features experimental
target/release/Tools Diagnose demo.dxfeed.com:7300 Quote,Trade AAPL,IBM --duration 20 -o diagnose.txt
```

### NetTest

`Tools NetTest p|c <address> -S <symbols> [options]` follows the NetTest specification (`nettest/1`) of the Graal SDK
kit. Mode `p` publishes the generated events through `-C` publisher endpoints at an optional total rate (`-r */<rate>`),
mode `c` subscribes `-C` feed endpoints to their slices of the symbols and reports the signed end-to-end lag of every
event. Both print a statistics block per `-s` period (the summary line, a line per instance and the runtime line of the
isolate); `Tools NetTest --help` (or `-h`, `-help`, anywhere outside the value of an option) lists every option. For
example, on loopback, a publisher and a consumer:

```shell
target/release/Tools NetTest p :6666 -S 100 -r */5k -s 1s --duration 10s
target/release/Tools NetTest c localhost:6666 -S 100 -C 2 -s 1s --duration 5s --summary c-summary.json
```

`--summary <file>` writes the JSON summary `nettest-summary/1` at the end of the run, through `<file>.tmp` and a rename;
logins, passwords and tokens in its arguments, addresses and error are masked (`-Ddxfeed.password=***`), as in the
error texts of the tools. `--metrics-port [<host>:]<port>` serves `GET /metrics` in the Prometheus text format and
prints its address in a line `{*NetTestMetrics-<name>*}`. The exit code is 0 for a run that ends by `--duration` or by
SIGINT and SIGTERM (status `ok` or `stopped_by_signal`), 1 for `no_data`, `nano_missing` and `error`, and 2 for a bad
command line, an unwritable `--summary` path or an option that the isolate rejects, all without a summary. The tool
takes SIGINT and SIGTERM (and SIGBREAK on Windows) once its isolate is up: a signal while the symbols are read ends it
with the summary of `stopped_by_signal` before the endpoints start, and a second signal ends the process at once, by the
default action of the signal, without the last block and the summary.

At the end `p` waits until its endpoints have processed what was published and only then closes them, so a tape
(`tape:<file>`, with `-Ddxfeed.wildcard.enable=true`) gets the records still in its buffer. With the role `PUBLISHER`
the buffer of the tape drops its oldest records when the tape falls behind, and `p` prints a warning at the start; with
`--role STREAM_PUBLISHER` (or `-c stream`) the publishing call waits for room instead, so the tape has every record:

```shell
target/release/Tools NetTest p "tape:trades.txt[format=text]" -c stream -S 10 --duration 1s -Ddxfeed.wildcard.enable=true
```

With the roles `STREAM_PUBLISHER` and `STREAM_FEED` the `-D` properties of the command line also go to the builder of
every endpoint, as the specification asks.

The SDK archive ships the kit of the specification in `docs/wrapper-guide/nettest/`. Its `monitoring/` has a Prometheus
configuration and a Grafana dashboard that watch the metrics of a run while it goes: list the `--metrics-port` addresses
of the tools in `targets.json`. The tool updates the connector and runtime values once per `-s` period, so keep the
`window` of the dashboard at least two periods long.

The tool has no differences from `nettest/1`. The choices the specification leaves to the tool:

- The summary: `tool.implementation` and the metrics label `tool` are `rust-api`, from the list of the specification;
  `tool.version` is the version of the crate; `tool.sdk_version`, `tool.qd_version` and the values of `build` come from
  the SDK at run time (`system::get_version` and `system::get_build_info`), and a value that the SDK cannot tell is
  `null`. `config.reuse_effective` is `false`, which the
  specification asks of a tool whose API copies the events anyway: the Rust API copies them into native structures on
  every call, so `--reuse` overwrites one batch in place and saves the Rust allocations only.
- The optional features: the tool has `quote` and `delivery`. `--event Quote` publishes and receives Quote with the
  roles and the contracts of Trade, and `--delivery poll` on `c` takes the events of each instance from an event queue
  of its subscription, which a thread of the instance polls with a timeout of 100 ms and at most 4096 events a poll;
  `config.delivery` of the summary names the delivery. `--legacy` is rejected with `unsupported option: --legacy`, the
  text that the specification gives for an optional option that a tool does not implement, as the Rust API has no
  deprecated publishing entry point; the tests skip the vectors of the kit that need it. `-X<option>` and
  `-XX:<option>` take `-Xmx`, `-Xms`, `-Xmn`, `-Xss` and `-XX:<option>` of the isolate, and a rejected one ends the
  run with 2; `-XX:+PrintGCSummary` is accepted but prints nothing, as the isolate is never torn down.
- The kit of the tests: the tests read the kit of the SDK archive, or the directory that the environment variable
  `NETTEST_KIT_DIR` names when the tools are built. With a kit older than the features `quote` and `delivery`, they
  skip its vectors that expect the errors of a tool without them and check the summary without `config.delivery`.
- The metrics: with the SDK, which reports `MESSAGE_CONNECTOR_IO_STATISTICS`, a scrape has every family of its side
  that the samples of the kit have, the connector statistics v2 included, and the connector lag only on `c`;
  `nettest_schedule_slip_seconds` has a value only with `-r`, as there is no schedule without it. The runtime,
  connection and connector values are those of the last reporter tick, so a scrape never calls into the isolate. The
  server speaks HTTP/1.0, one request at a time, and reads a request head of at most 8192 bytes within 2 seconds. An
  IPv6 host of `--metrics-port` is printed in brackets, as a URL writes it: `http://[::1]:9100/metrics`.
- The stop of `p`: the tool waits for a publishing call in progress, which with `STREAM_PUBLISHER` may wait for room in
  a full buffer, and never interrupts it, as the Rust API cannot interrupt a call into the isolate.
- A test hook: the environment variable `DXFG_NETTEST_WATCHDOG=<ms after a record>,<ms after the connection>`
  shortens the watchdog of `c` for tests; it is not part of the usage.

## Samples

The samples follow the samples of the dxFeed Java API and have the names and groups of the samples of the C++ API.
Each one is a binary of the `dxfeed-graal-samples` package in `samples/<Group>/<Name>Sample`; started without its
required arguments, it prints its usage.

The Samples archive of a [release](https://github.com/dxFeed/dxfeed-graal-rust-api/releases) holds all of them built,
with the SDK library and `dxfeed.system.properties` in its `bin/` (see [Tools](#tools)).

A sample that uses the default feed reads its address from the `dxfeed.system.properties` file in the current
directory, so run it from its directory, which holds that file:

```bash
cd samples/API/PrintQuoteEventsSample
cargo run --bin PrintQuoteEventsSample -- AAPL
```

The `DXFEED_dxfeed.address` environment variable overrides the file (see [System Properties](#system-properties)):

```bash
env DXFEED_dxfeed.address=demo.dxfeed.com:7300 cargo run --bin PrintQuoteEventsSample -- AAPL
```

The build script of the samples puts the SDK library next to them, so a built sample also runs outside cargo
(see [Running and Deployment](#running-and-deployment)):

```bash
cargo build --release -p dxfeed-graal-samples
cd samples/API/PrintQuoteEventsSample
../../../target/release/PrintQuoteEventsSample AAPL
```

The list of the samples with their descriptions is in [samples/README.md].

## Stability

`dxfeed-graal` and `dxfeed-graal-build` follow [Semantic Versioning](https://semver.org) since 1.0.0: a patch release
fixes bugs, a minor release adds to the API and may move to a newer SDK, and only a major release breaks code that
builds against the public API.

- The event types, `InstrumentProfile`, `Symbol`, `PollResult` and the enums that mirror Java enums are
  `#[non_exhaustive]`: a minor release may add fields and variants as the SDK and the Java API grow. Make an event with
  `new` and field writes, and match these enums with a wildcard arm.
- The feature `experimental` is outside this promise: its items wrap SDK functions that the SDK may change in a minor
  release, so they may change in a minor release of the crate too.
- Items hidden from the documentation, such as the module `__private`, are not part of the API.
- The behavior that comes from the SDK and the Java API follows them: a newer SDK may fix or change it. The texts of
  `Debug` and of the errors may change in any release; `Display` of the events follows Java `toString`.
- The feature `stream` implements the `Stream` trait of futures-core 0.3. A futures-core 1.0 will get a feature of its
  own; the 0.3 one stays until the next major release.
- The minimum supported Rust version is 1.88. Raising it is a minor release, never a patch, and the release notes say
  so.
- `dxfeed-graal-sys`, the raw bindings, has a SemVer of its own: a major release when the SDK removes or changes a
  function that it exports. The build metadata of its version names the SDK (`+sdk.X.Y.Z`); the crate calls only the
  `v4` generation of the SDK functions.
- Every release names the SDK it is built with: in the version of `dxfeed-graal-sys`, the release notes and the badge
  above.

## Current State

The API covers the dxFeed Java API 3.360 wherever the SDK exports it. Deprecated Java members are left out, among them
`PriceLevelService.getCandles` and `PriceLevelCandle`; `Schedule.verifySchedule` and `Schedule.verifyDefaults` wait for
SDK exports.
The few items that the SDK still marks experimental are behind the cargo feature `experimental` (see
[Other Features][docs/FEATURES.md#other-features]) and outside the promise of [Stability](#stability).

The endpoint roles, event types, symbols, models, services and other features are listed in
[docs/FEATURES.md].

[docs/FEATURES.md]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/docs/FEATURES.md
[docs/FEATURES.md#other-features]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/docs/FEATURES.md#other-features
[HOW_TO_DEVELOP.md]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/HOW_TO_DEVELOP.md
[HOW_TO_RELEASE.md]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/HOW_TO_RELEASE.md
[LICENSE]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/LICENSE
[ReleaseNotes.md]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/ReleaseNotes.md
[samples]: https://github.com/dxFeed/dxfeed-graal-rust-api/tree/main/samples
[samples/API/LoginHandlerSample/main.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/samples/API/LoginHandlerSample/main.rs
[samples/build.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/samples/build.rs
[samples/File/TapeWriterSample/main.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/samples/File/TapeWriterSample/main.rs
[samples/README.md]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/samples/README.md
[SECURITY.md]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/SECURITY.md
[tools/src/connect.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/connect.rs
[tools/src/diagnose.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/diagnose.rs
[tools/src/dump.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/dump.rs
[tools/src/help.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/help.rs
[tools/src/latency_test.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/latency_test.rs
[tools/src/main.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/main.rs
[tools/src/net_test.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/net_test.rs
[tools/src/perf_test.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/perf_test.rs
[tools/src/qds.rs]: https://github.com/dxFeed/dxfeed-graal-rust-api/blob/main/tools/src/qds.rs
