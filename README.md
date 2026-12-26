<picture>
 <source media="(prefers-color-scheme: dark)" srcset="docs/images/logo_dark.svg">
 <img alt="dxFeed" src="docs/images/logo_light.svg">
</picture>

This package provides access to [dxFeed market data](https://dxfeed.com/market-data/).
The library is built as a language-specific wrapper over
the [dxFeed Graal Native](https://github.com/dxFeed/dxfeed-graal-native-sdk) library,
which was compiled with [GraalVM Native Image](https://www.graalvm.org/latest/reference-manual/native-image/)
and [dxFeed Java API](https://docs.dxfeed.com/dxfeed/api/overview-summary.html) (our flagman API).

[![Build](https://github.com/dxFeed/dxfeed-graal-rust-api/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/dxFeed/dxfeed-graal-rust-api/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/dxFeed/dxfeed-graal-rust-api?include_prereleases)](https://github.com/dxFeed/dxfeed-graal-rust-api/releases)
[![Crates.io](https://img.shields.io/crates/v/dxfeed-graal)](https://crates.io/crates/dxfeed-graal)
[![docs.rs](https://img.shields.io/docsrs/dxfeed-graal)](https://docs.rs/dxfeed-graal)
![Graal Native SDK](https://img.shields.io/badge/Graal%20Native%20SDK-v3.21.1-yellow)
![Platform](https://img.shields.io/badge/platform-win--x64%20%7C%20linux--x64%20%7C%20linux--aarch64%20%7C%20osx--x64%20%7C%20osx--aarch64-lightgrey)
![Rust](https://img.shields.io/badge/Rust-1.88%2B-blueviolet)
[![License](https://img.shields.io/badge/license-MPL--2.0-orange)](LICENSE)

## Table of Contents

- [Overview](#overview)
  * [Implementation Details](#implementation-details)
- [Documentation](#documentation)
- [Requirements](#requirements)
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
  * [System Properties](#system-properties)
  * [Threads and Listeners](#threads-and-listeners)
  * [Async](#async)
  * [Closing and Exit](#closing-and-exit)
- [Tools](#tools)
- [Samples](#samples)
- [Stability](#stability)
- [Current State](#current-state)
- [How To Develop](HOW_TO_DEVELOP.md)
- [How To Release](HOW_TO_RELEASE.md), [Release Notes](ReleaseNotes.md)
- [Security Policy](SECURITY.md)
- [License](LICENSE)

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

As a result, we get a full-featured, similar performance as with Java API.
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

- [glibc][glibc]: 2.17+ (from Oracle Linux 7)
- [musl][musl]: not supported

#### Libpthread and libz compatibility

The SDK library needs `libpthread.so.0` and `libz.so.1`.

[glibc]: https://www.gnu.org/software/libc/

[musl]: https://musl.libc.org/

### macOS

| OS             | Version | Architectures |
|----------------|---------|---------------|
| [macOS][macOS] | 10.15+  | x64           |
| [macOS][macOS] | 11+     | Arm64         |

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

The build script of `dxfeed-graal-sys` gets SDK 3.21.1 in one of these ways:

- `DXFEED_GRAAL_SDK_DIR` names an unpacked SDK archive (`graal-native-sdk-<version>-<platform>.zip` from the
  [release](https://github.com/dxFeed/dxfeed-graal-native-sdk/releases/tag/v3.21.1)). Use it for offline builds. Its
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
The [samples](samples) deploy the library this way (see [`samples/build.rs`](samples/build.rs)), and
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

The [LoginHandlerSample](samples/API/LoginHandlerSample/main.rs) shows the whole cycle offline, against a local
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

The [TapeWriterSample](samples/File/TapeWriterSample/main.rs) writes quotes to a tape both ways.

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

`Promise` and `AnyOf` implement `IntoFuture`: async code awaits them on any executor (tokio, async-std, smol or
another). The crate depends on no runtime, and the futures need no cargo feature.

```rust
let quote = feed.get_last_event_promise::<Quote>("AAPL")?.await?;
```

- The future keeps its promise: `cancel()` makes it ready at once with a `CancellationException`, so a timeout is a
  timer of the runtime plus `cancel()`. With tokio:

  ```rust
  let mut quote = feed.get_last_event_promise::<Quote>("AAPL")?.into_future();
  let quote = tokio::select! {
      result = &mut quote => result?,
      _ = tokio::time::sleep(Duration::from_secs(10)) => {
          quote.cancel()?;
          return Err(Error::Timeout);
      }
  };
  ```

- Dropping a future does not cancel the request, as dropping a promise does not.
- The handler of a feed request runs on the executor of its endpoint: with a `ManualExecutor`, the future becomes ready
  inside `process_all_pending`. Closing the endpoint does not complete a pending request, so its future stays pending
  until it is cancelled.
- `system::shutdown()` makes the pending futures ready with `Error::ShutDown`.

The requests that block a thread for a network round trip have `_async` variants, which run the request on another
thread and return a `RequestFuture`: `HistoryEndpoint::get_time_series_async`, the `get_orders_async`,
`get_quotes_async` and `get_auth_order_source_async` of `PriceLevelService`, and the `read_from_file_async` reads of
`InstrumentProfileReader` (also `_with_credentials` and `_with_token`).

```rust
let candles = endpoint.get_time_series_async::<Candle>("IBM{=h}", from, to).await?;
```

- Dropping the future of a history request or of a profile read cancels it: its connection is closed and its thread is
  free. So a timeout of the whole request is a timer of the runtime that drops the future.
- `HistoryEndpointBuilder::with_connect_timeout` and `with_read_timeout` limit the wait for a history service that does
  not answer, `InstrumentProfileReader::with_async_timeouts` does so for the async reads of profiles. The defaults are
  30 and 60 seconds.
- The history requests of all endpoints share a pool of the SDK with at most 16 threads, unless
  `HistoryEndpointBuilder::with_executor` gives an executor; the reads of profiles have 16 threads too. Further requests
  wait for a free thread.
- The SDK cannot interrupt a request of `PriceLevelService`: dropping the future drops the result, and the thread stays
  until the request ends. Limit it with `set_request_sending_timeout` and `set_request_running_timeout`; there is no
  running timeout by default. `close` fails the requests in progress.
- Dropping the endpoint, the client or the reader meanwhile does not fail a request.
- `system::shutdown()` makes a pending `RequestFuture` ready with `Error::ShutDown`; a request made later is ready
  with it at once and is not sent.

A subscription turns into an `EventStream` of owned events, which owns the subscription. Make the stream before adding
symbols: the SDK refuses a listener of a subscription that has symbols.

```rust
let mut quotes = feed.create_subscription::<Quote>()?.into_stream()?;
quotes.subscription().add_symbols(["AAPL", "IBM"])?;
while let Some(quote) = quotes.next().await {
    println!("{quote}");
}
```

- The listener of the stream copies each batch into a buffer and wakes the task once; it never waits for the consumer.
  The buffer holds 65 536 events by default and drops the oldest ones when more come, counting them in `dropped()`;
  `into_stream_with(StreamOptions::bounded(n))` changes the capacity, and `StreamOptions::unbounded()` keeps every
  event.
- `into_stream_with(StreamOptions::event_queue())` takes the events from the event queue of the subscription instead,
  on a thread of the stream and only while a task waits for them. Meanwhile they stay in the SDK: it keeps the last
  quote (and other lasting event) of each symbol, keeps trades and other events in the buffer of the subscription, and
  an endpoint of `Role::StreamFeed` stops receiving data rather than dropping it. `dropped()` counts the events that the
  SDK lost. `close_and_await_termination()` does not wait for the consumer: the stream takes what the queue holds.
- An untyped stream (`create_subscription_with_types`) yields `Event` and skips the events of types the crate does not
  map, counting them in `skipped()`.
- The stream yields `None` after its buffered events once it is closed with `close()`, its subscription is closed, the
  endpoints of all the feeds of its subscription are closed, or `system::shutdown()` runs. Dropping the stream closes
  its subscription.
- With the cargo feature `stream`, `EventStream` implements `futures_core::Stream`, for the `StreamExt` of `futures` or
  `tokio-stream`.

A `SharedEventQueue` turns into a `TaggedEventStream` of the events of all its subscriptions, each with the tag it was
attached with:

```rust
let mut events = SharedEventQueue::new()?.into_stream()?;
let quotes = feed.create_subscription::<Quote>()?;
let trades = feed.create_subscription::<Trade>()?;
events.queue().attach(&quotes, 1)?;
events.queue().attach(&trades, 2)?;
quotes.add_symbols(["AAPL"])?;
trades.add_symbols(["AAPL"])?;
while let Some((tag, event)) = events.next().await {
    println!("{tag}: {event}");
}
```

- The stream owns the queue but not the subscriptions: keep them, as dropping one closes it.
- It polls the queue as an event-queue stream does: on a thread of the stream, only while a task waits for events, so
  the SDK conflates the lasting events meanwhile. The work of the executor of the queue (`queue().get_executor()`), such
  as the listeners of the models built with it, runs in those polls; it waits while no task waits for events. So a call
  that waits for that work, such as `detach_subscription_and_clear()` of a subscription with that executor, never
  returns in the task that consumes the stream.
- It skips the events of types the crate does not map (`skipped()`) and counts the events that the SDK lost
  (`dropped()`). `close_and_await_termination()` of an endpoint does not wait for the consumer.
- It yields `None` after its buffered events once it is closed with `close()`, its queue is closed, or
  `system::shutdown()` runs; closing an endpoint does not end it. Dropping it closes the queue. With the feature
  `stream` it implements `futures_core::Stream`.

The models stream whole items into a `ModelStream`, which owns the model and gives it with `model()` for changes. It is
built in place of the listener: `build_stream()` of the builder, or `OrderBookModel::into_stream()`.

```rust
let mut orders = IndexedTxModel::<Order>::new_builder()
    .with_feed(&feed)
    .with_symbol("AAPL")
    .with_sources([OrderSource::NTV])
    .build_stream()?;
while let Some(tx) = orders.next().await {
    println!("{} from {}: {} orders", if tx.is_snapshot { "snapshot" } else { "update" }, tx.source, tx.events.len());
}
```

- `IndexedTxModel` and `TimeSeriesTxModel` yield a `Transaction` per call of their listener: the source, the owned
  events and whether they are a snapshot. A transaction or a snapshot is never split.
- `MarketDepthModel` and `OrderBookModel` yield `BookSides`, the whole buy and sell sides after a change.
- The listener never waits for the consumer. When the consumer lags, a snapshot drops the buffered transactions of its
  source and a book replaces the buffered book, both counted in `superseded()`; otherwise the buffer of transactions
  grows until the consumer takes them.
- A model stream ends as an event stream does: on `close()` (which closes the model), when the model is closed, when the
  endpoints of all its feeds are closed, or on `system::shutdown()`. Dropping it closes the model.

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

[Tools](tools/src/main.rs) is a collection of utilities that allow you to subscribe to various market events for the
specified symbols. It is one binary, `Tools`, whose first argument names the tool; `Tools Help <tool>` describes the
arguments of a tool, and `Tools Help contents` lists the help articles, such as the address format and the tape
options:

- [x] [Connect](tools/src/connect.rs) connects to the specified address(es) and subscribes to the specified events
  with the specified symbol
- [x] [Diagnose](tools/src/diagnose.rs) checks the way to the data of an address step by step (DNS, a TCP connect to
  each IP address, the states and the connection errors of the endpoint, the events of each type and the last event
  per symbol) and prints a report with a verdict, which is also the exit code: 0 for DATA, 2 for PARTIAL DATA, 3 for
  CONNECTED, NO DATA, 4 for CANNOT CONNECT, 5 for CANNOT RESOLVE, 1 for an error. Logins, passwords and tokens are
  masked in the output and in the report file (`-o`); `--compare <address>` diagnoses a second address and compares
  the two. It needs the cargo feature `experimental`, which the release archives have
- [x] [Dump](tools/src/dump.rs) dumps all events received from address. This was designed to retrieve data from a
  file
- [x] [PerfTest](tools/src/perf_test.rs) connects to the specified address(es) and calculates performance counters
  (events per second, memory usage, CPU usage, etc.), with the heap and the garbage collections of the Graal isolate
- [x] [LatencyTest](tools/src/latency_test.rs) connects to the specified address(es) and calculates latency
- [x] [NetTest](tools/src/net_test.rs) publishes generated Trade, TimeAndSale or Quote events (`p`) or receives them and
  reports the end-to-end lag (`c`), printing the statistics lines of the QD tool NetTest, as the NetTest of the C API
  does; see [NetTest](#nettest) below
- [x] [Qds](tools/src/qds.rs) collection of tools ported from the Java qds-tools. `connect` with a tape and the
  stream or history contract (`Qds "connect <address> Quote AAPL -c stream -t quotes.txt"`) drops the oldest records it
  has not written yet when the tape falls behind, with only "records skipped" lines and a `Dropped:` counter in the
  log; a text tape falls behind much sooner than with the Java tools, so record a fast feed to a binary tape
- [x] [Help](tools/src/help.rs) shows the help screens of the tools and the help articles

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

### API

- [x] [AuthSample](samples/API/AuthSample/main.rs)
  demonstrates how to connect to an endpoint that requires an authentication token, subscribe to market data events,
  and handle periodic token updates
- [x] [ConnectSample](samples/API/ConnectSample/main.rs)
  demonstrates how to connect to the endpoint and subscribe to various market events
- [x] [DXFeedFilterSample](samples/API/DXFeedFilterSample/main.rs)
  demonstrates how a feed filter accepts subscriptions and events by symbol patterns, classifies them into named
  categories and backs the updates of dynamic filters with its tracker; it needs no connection (cargo feature
  `experimental`: `cargo run --features experimental --bin DXFeedFilterSample`)
- [x] [LoginHandlerSample](samples/API/LoginHandlerSample/main.rs)
  demonstrates how a login handler gives a connection an auth token whenever the server asks for one, and how to
  renew the token without a restart; without arguments it starts a local publisher that requires a login, so it runs
  offline
- [x] [PrintQuoteEventsSample](samples/API/PrintQuoteEventsSample/main.rs)
  is a simple demonstration of how to subscribe to the `Quote` event, using the `DXFeed` instance singleton and the
  `dxfeed.system.properties` file
- [x] [PublishProfilesSample](samples/API/PublishProfilesSample/main.rs)
  is a simple demonstration of how to publish market events
- [x] [RequestProfileSample](samples/API/RequestProfileSample/main.rs)
  using an address like `localhost:7700` and a symbol like `A:TEST`, connects to the running `PublishProfilesSample`
  sample, prints the profile of the symbol and exits
- [x] [QuoteAndTradeSample](samples/API/QuoteAndTradeSample/main.rs)
  demonstrates how to create multiple event listeners and subscribe to `Quote` and `Trade` events
- [x] [ReconnectSample](samples/API/ReconnectSample/main.rs)
  demonstrates how to connect to an endpoint, subscribe to market data events, and handle reconnections and
  re-subscribing

### Candle

- [x] [CandleSample](samples/Candle/CandleSample/main.rs)
  demonstrates how to subscribe to `Candle` events from a time with the candle symbol attributes
- [x] [CandleDataSample](samples/Candle/CandleDataSample/main.rs)
  demonstrates how to query the CandleData service using the `HistoryEndpoint`
- [x] [FetchDailyCandlesSample](samples/Candle/FetchDailyCandlesSample/main.rs)
  demonstrates how to fetch the candles of the last N days for a symbol

### Console

The terminal variants of the [UI](#ui) samples run in any terminal and build with the cargo feature `tui`. They take
the whole screen, show the last message of the log of the SDK on their bottom line and quit on `q` or Esc:

```bash
cd samples/Console/TimeAndSalesConsoleSample
cargo run --features tui --bin TimeAndSalesConsoleSample -- AAPL
```

- [x] [CandleChartConsoleSample](samples/Console/CandleChartConsoleSample/main.rs)
  draws the newest candles of a candle symbol from a from-time as a candlestick chart in the terminal with
  `TimeSeriesTxModel`
- [x] [LastEventConsoleSample](samples/Console/LastEventConsoleSample/main.rs)
  demonstrates how to subscribe to various market events with the dxFeed API, cache them in memory, and take
  snapshots of these events based on user input
- [x] [TimeAndSalesConsoleSample](samples/Console/TimeAndSalesConsoleSample/main.rs)
  shows the last trades of a symbol in a table in the terminal with `IndexedTxModel` and the description of the
  instrument from `Profile`

### File

- [x] [ConvertTapeFileSample](samples/File/ConvertTapeFileSample/main.rs)
  demonstrates how to convert one tape file to another tape file with optional intermediate processing or filtering
- [x] [FileParserSample](samples/File/FileParserSample/main.rs)
  demonstrates how to read events from a tape file
- [x] [WriteTapeFileSample](samples/File/WriteTapeFileSample/main.rs)
  demonstrates how to write events to a tape file
- [x] [TapeWriterSample](samples/File/TapeWriterSample/main.rs)
  demonstrates how to write QD records to a tape file with the QTP writer of the SDK, without an endpoint (cargo
  feature `experimental`: `cargo run --features experimental --bin TapeWriterSample`)

### IPF

- [x] [IpfSample](samples/IPF/IpfSample/main.rs)
  is a simple demonstration of how to get instrument profiles
- [x] [IpfSymbolFilterSample](samples/IPF/IpfSymbolFilterSample/main.rs)
  demonstrates how to use the symbols of an instrument profile source as a filter
- [x] [IpfLiveSample](samples/IPF/IpfLiveSample/main.rs)
  is a simple demonstration of how to get live updates of instrument profiles
- [x] [IpfWriteSample](samples/IPF/IpfWriteSample/main.rs)
  demonstrates how to write instrument profiles to a file (zip, gzip or plain text by its name) and read them back
- [x] [OptionChainSample](samples/IPF/OptionChainSample/main.rs)
  demonstrates how to build option chains, and prints quotes for nearby option strikes

### Model

- [x] [SimpleOrderBookSample](samples/Model/SimpleOrderBookSample/main.rs)
  demonstrates how to build an order book of a symbol and an order source with `IndexedEventTxModel`
- [x] [IncOrderSnapshotSample](samples/Model/IncOrderSnapshotSample/main.rs)
  demonstrates how to subscribe to the `Order` event and handle snapshots and updates
- [x] [MultipleMarketDepthSample](samples/Model/MultipleMarketDepthSample/main.rs)
  demonstrates how to use the `MarketDepthModel` to manage and display order books for multiple symbols
- [x] [PriceLevelBookSample](samples/Model/PriceLevelBookSample/main.rs)
  demonstrates how to compile a price level book (market by price) that aggregates individual orders (market by
  order)
- [x] [MarketDepthModelSample](samples/Model/MarketDepthModelSample/main.rs)
  demonstrates how to use the `MarketDepthModel`
- [x] [OrderBookModelSample](samples/Model/OrderBookModelSample/main.rs)
  demonstrates how to use the `OrderBookModel` to build an order book and choose its orders with a filter

### Schedule

- [x] [ScheduleSample](samples/Schedule/ScheduleSample/main.rs)
  demonstrates how to get various scheduling information for instruments

### OnDemand

- [x] [OnDemandSample](samples/OnDemand/OnDemandSample/main.rs)
  demonstrates how to use the dxFeed on-demand history data replay service API

### ORCS

- [x] [PriceLevelServiceClientSample](samples/Orcs/PriceLevelServiceClientSample/main.rs)
  demonstrates how to get the price levels and the quotes of a symbol for a period from the Order Reconstruction
  Service (ORCS) with `PriceLevelService`

### UI

The window samples need a display with OpenGL 2 or later (X11 or Wayland on Linux) and one of the system fonts they
look for (Segoe UI or Arial on Windows, Helvetica, SF or Arial on macOS, DejaVu Sans, Liberation Sans or Noto Sans on
Linux): they embed none. They build with the cargo feature `gui`, so the samples without it pull no window toolkit:

```bash
cd samples/UI/DXFeedTimeAndSalesSample
cargo run --features gui --bin DXFeedTimeAndSalesSample
```

- [x] [DXFeedCandleChartSample](samples/UI/DXFeedCandleChartSample/main.rs)
  draws the candles of a candle symbol from a from-time as a candlestick chart with `TimeSeriesTxModel`
- [x] [DXFeedMarketDepthSample](samples/UI/DXFeedMarketDepthSample/main.rs)
  shows the bid and ask orders of a symbol with `OrderBookModel`, its filter and lot size, and the description of the
  instrument from `Profile`
- [x] [DXFeedPriceLevelBookSample](samples/UI/DXFeedPriceLevelBookSample/main.rs)
  shows the price levels of a symbol that the `PriceLevelBook` of `PriceLevelBookSample` sums up from the orders of a
  market-by-order source, with the depth and the aggregation period changed in the running book
- [x] [DXFeedTimeAndSalesSample](samples/UI/DXFeedTimeAndSalesSample/main.rs)
  shows the last trades of a symbol with `IndexedTxModel` and the description of the instrument from `Profile`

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
[Other Features](#other-features)) and outside the promise of [Stability](#stability).

### Endpoint Roles

- [x] [FEED](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#FEED) (`Role::Feed`) connects to
  the remote data feed provider and is optimized for real-time or delayed data processing, this is a default role
- [x] [STREAM_FEED](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#STREAM_FEED)
  (`Role::StreamFeed`) is similar to FEED and also connects to the remote data feed provider but is designed for bulk
  data parsing from files
- [x] [PUBLISHER](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#PUBLISHER)
  (`Role::Publisher`) connects to the remote publisher hub (also known as multiplexor) or creates a publisher on the
  local host ([WriteTapeFileSample](samples/File/WriteTapeFileSample/main.rs))
- [x] [STREAM_PUBLISHER](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#STREAM_PUBLISHER)
  (`Role::StreamPublisher`) is similar to PUBLISHER and also connects to the remote publisher hub, but is designed for
  bulk data publishing
- [x] [LOCAL_HUB](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#LOCAL_HUB)
  (`Role::LocalHub`) is a local hub without the ability to establish network connections. Events published via
  publisher are delivered to local feed only
- [x] [ON_DEMAND_FEED](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#ON_DEMAND_FEED)
  (`Role::OnDemandFeed`) is similar to FEED, but it is designed to be used with `OnDemandService` for historical data
  replay only

### Event Types

- [x] [Order](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Order.html) is a snapshot of the full
  available market depth for a symbol
- [x] [SpreadOrder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/SpreadOrder.html) is a snapshot of the
  full available market depth for all spreads
- [x] [AnalyticOrder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/AnalyticOrder.html) represents an
  extension of Order introducing analytic information, e.g., adding iceberg-related information to this order
- [x] [OrderBase](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/OrderBase.html) holds the common fields
  of the order events; it is received only, as Java refuses to publish it
- [x] [Trade](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Trade.html) is a snapshot of the price and
  size of the last trade during regular trading hours and an overall day volume and day turnover
- [x] [TradeETH](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/TradeETH.html) is a snapshot of the price
  and size of the last trade during extended trading hours and the extended trading hours day volume and day turnover
- [x] [Candle](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/candle/Candle.html) - event with open, high, low,
  and close prices and other information for a specific period
- [x] [DailyCandle](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/candle/DailyCandle.html) (deprecated in Java)
  is the former daily candle with additional properties, which have moved to `Candle`
- [x] [Quote](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Quote.html) is a snapshot of the best bid and
  ask prices and other fields that change with each quote
- [x] [Profile](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Profile.html) is a snapshot that contains
  the security instrument description
- [x] [Summary](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Summary.html) is a snapshot of the trading
  session, including session highs, lows, etc.
- [x] [TimeAndSale](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/TimeAndSale.html) - represents a trade
  or other market event with price, like market open/close price, etc.
- [x] [Greeks](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/option/Greeks.html) is a snapshot of the option
  price, Black-Scholes volatility, and Greeks
- [x] [Series](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/option/Series.html) is a snapshot of computed
  values available for all options series for a given underlying symbol based on options market prices
- [x] [TheoPrice](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/option/TheoPrice.html) is a snapshot of the
  theoretical option price computation that is periodically performed
  by [dxPrice](http://www.devexperts.com/en/products/price.html) model-free computation
- [x] [Underlying](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/option/Underlying.html) is a snapshot of
  computed values available for an option underlying symbol based on the market’s option prices
- [x] [Message](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/misc/Message.html) is an event with an
  application-specific attachment
- [x] [TextMessage](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/misc/TextMessage.html) is a message event
  with a text payload
- [x] [Configuration](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/misc/Configuration.html) is a configuration
  event with an application-specific attachment and a version
- [x] [TextConfiguration](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/misc/TextConfiguration.html) is a
  configuration event with a text payload and a version
- [x] [OptionSale](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/OptionSale.html) is an event that
  represents a trade or another market event with the price (for example, market open/close price, etc.) for each
  option symbol listed under the specified Underlying
- [x] [OtcMarketsOrder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/OtcMarketsOrder.html) represents
  an extension of `Order` for the symbols traded on the OTC Markets
- [x] [OrderImbalance](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/OrderImbalance.html) shows the
  imbalance between buy and sell orders during auctions
- [x] [NuamOrder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/custom/NuamOrder.html) is an extension of
  `Order` for the NUAM exchange
- [x] [NuamTrade](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/custom/NuamTrade.html) is an extension of
  `Trade` for the NUAM exchange
- [x] [NuamTimeAndSale](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/custom/NuamTimeAndSale.html) is an
  extension of `TimeAndSale` for the NUAM exchange
- [x] [MarketMaker](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/MarketMaker.html) is the bid and ask of
  a market maker on an exchange

All of them print in the format of Java's `toString`, and each has the event symbol and the event time, owned
(`Event`) or borrowed (`EventRef` and the views). `EventType::get_name`, `FromStr` and `EventType::ALL` name and list
the types.

### Subscription Symbols

- [x] String is a string representation of the symbol (`Symbol::String`)
- [x] [TimeSeriesSubscriptionSymbol](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/osub/TimeSeriesSubscriptionSymbol.html)
  represents subscription to time-series events (`Symbol::time_series`)
- [x] [IndexedEventSubscriptionSymbol](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/osub/IndexedEventSubscriptionSymbol.html)
  represents subscription to a specific source of indexed events (`Symbol::indexed`), with the order sources
- [x] [WildcardSymbol.ALL](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/osub/WildcardSymbol.html#ALL) represents
  a *wildcard* subscription to all events of the specific event type (`Symbol::Wildcard`)
- [x] [CandleSymbol](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/candle/CandleSymbol.html) symbol used with
  `DXFeedSubscription` to subscribe for `Candle` events, with all its attributes, `CandlePeriod` parsing and
  `MarketEventSymbols`

### Subscriptions & Models

- [x] [DXFeedSubscription](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXFeedSubscription.html) is a
  subscription for a set of symbols and event types: typed and untyped, with listeners, change listeners (with
  `configuration_changed`), the symbols
  (`set_symbols`, `get_symbols`, `get_decorated_symbols`, `clear`), the aggregation period, the events batch limit,
  dropped events, executors, and standalone subscriptions attached to feeds; `DXFeedTimeSeriesSubscription` for time
  series
- [x] [DXPublisher](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXPublisher.html) publishes events, and its
  observable subscription tells which symbols are subscribed
- [x] [GetLastEvent](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXFeed.html#getLastEvent-E-)
  returns the last event for the specified event instance; also `get_last_event_if_subscribed`, `get_last_events`,
  `get_last_event_promise` and `get_last_events_promises`
- [x] [GetTimeSeriesPromise](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXFeed.html#getTimeSeriesPromise-java.lang.Class-java.lang.Object-long-long-)
  requests time series events for the specified event type, symbol, and time range; also
  `get_indexed_events_promise`
- [x] [Promise](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/promise/Promise.html) with `when_done`,
  `when_done_async` and `complete`, `Promises::all_of` and `Promises::any_of`; promises created in Rust with
  `Promise::new`, `Promise::completed` and `Promise::failed`, failed with `complete_exceptionally` and a
  `JavaExceptionClass`
- [x] Async: `Promise` and `AnyOf` are awaited with `.await` on any executor (`IntoFuture`), with `cancel()` on the
  future and `Error::ShutDown` on `system::shutdown()`; the blocking network requests of the history service, the price
  level service and the instrument profile reader have `_async` variants (`RequestFuture`); subscriptions turn into
  streams of owned events (`EventStream`, `futures_core::Stream` with the feature `stream`) with a bounded buffer that
  drops the oldest events, or over the event queue of the subscription, with the conflation of the SDK while the
  consumer lags; a `SharedEventQueue` turns into a stream of events with tags (`TaggedEventStream`); the transactional
  models, the market depth model and the order book model stream whole transactions and books (`ModelStream`)
- [x] Event queues: the events of subscriptions polled on a thread of the application (`EventQueue`), and a
  `SharedEventQueue` with tags whose executor runs the models, the collector and the promise handlers in the polls
- [x] Transactional models of indexed and time-series events: `IndexedTxModel`, `TimeSeriesTxModel`,
  `IndexedEventTxModel`
- [x] Market depth model of orders: `MarketDepthModel`
- [x] List models: `OrderBookModel`, `IndexedEventModel`, `TimeSeriesEventModel` and their `ObservableListModel`

### IPF & Schedule

- [x] [InstrumentProfile](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/InstrumentProfile.html) represents basic
  profile information about a market instrument, with typed fields
  ([IpfSample](samples/IPF/IpfSample/main.rs))
- [x] [InstrumentProfileReader](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/InstrumentProfileReader.html) reads
  instrument profiles from files, URLs and bytes using Instrument Profile Format (IPF)
- [x] [InstrumentProfileWriter](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/InstrumentProfileWriter.html)
  writes instrument profiles to files and bytes
- [x] [InstrumentProfileConnection](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/live/InstrumentProfileConnection.html)
  connects to an instrument profile URL and reads instrument profiles with support of streaming live updates
- [x] [InstrumentProfileCollector](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/live/InstrumentProfileCollector.html)
  collects instrument profile updates and provides the live instrument profiles list, with generations
  ([IpfLiveSample](samples/IPF/IpfLiveSample/main.rs))
- [x] `InstrumentProfileHandle` keeps a profile in the SDK as a Java object: the reader, the writer, the collector
  (updates, view and listeners) and the schedule lookups take and give handles next to Rust copies, so a large IPF
  file is read, filtered, written and looked up without copying every profile; reading and writing take a few times
  less time than with copies. The collector takes the handles it is given and gives read-only ones, so the profiles
  it stores cannot be modified
- [x] `IpfSymbolFilter` accepts the symbols of an instrument profile source, as the filter `ipf[<address>,update=1h]`
  of an address does ([IpfSymbolFilterSample](samples/IPF/IpfSymbolFilterSample/main.rs))
- [x] [OptionChainsBuilder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/option/OptionChainsBuilder.html) builds
  option chains ([OptionChainSample](samples/IPF/OptionChainSample/main.rs))
- [x] The glossary: `PriceIncrements`, `Cfi` and additional underlyings
- [x] [Schedule](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/schedule/Schedule.html) provides API to retrieve and
  explore various exchanges’ trading schedules and different financial instrument classes: days, sessions, holidays,
  venues, the schedule defaults, UTC and NYSE, the `accept` of the day and session filters, and custom filters with a
  Rust predicate
  ([ScheduleSample](samples/Schedule/ScheduleSample/main.rs))

### Services

- [x] [OnDemandService](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ondemand/OnDemandService.html) provides on-demand
  historical tick data replay controls, with property change listeners
  ([OnDemandSample](samples/OnDemand/OnDemandSample/main.rs))
- [x] `PriceLevelService` gets the price levels and the quotes of the Order Reconstruction Service (ORCS), with
  `PriceLevelChecker` and `AuthOrderSource`
  ([PriceLevelServiceClientSample](samples/Orcs/PriceLevelServiceClientSample/main.rs))
- [x] `HistoryEndpoint` gets candles and time and sales from the history service
  ([CandleDataSample](samples/Candle/CandleDataSample/main.rs))

### Other Features

- [x] System properties, the `dxfeed.system.properties` file and `DXFEED_*` environment variables, the default
  endpoint and feed (`get_instance`)
- [x] Endpoint properties, states and state listeners, `reconnect`, `disconnect_and_clear`, `await_processed`,
  `await_not_connected`, user and password, `AuthToken`, event types and aggregation period info
- [x] [Message connectors](#message-connectors) of an endpoint: their addresses, states, connections, statistics and
  control (start, stop, restart, reconnect, the reconnect delay)
- [x] `TimeFormat`, `TimePeriod`, `TimeZone`, the logging bridge (`logging`) and executors with thread pools
- [x] `close_and_await_termination`, explicit shutdown and clean process exit
- [x] Isolate arguments (heap size, GC options) and the runtime statistics of the isolate
- [x] Errors without a caller: `ErrorManager` with a handler and a journal
- [x] [Login handlers](#login-handlers) (`LoginHandler`): tokens of the connections renewed without a restart
- [x] Deployment of the SDK library next to executables, a download cache for the SDK archive
- [x] The [Tools](#tools) binary and the QDS tools of the SDK (`qds::Tools`): the symbol list parser and the
  qds-tools runner
- [x] With the cargo feature `experimental`: feed filters (`DXFeedFilter`, its builder and its tracker with
  listeners), the ready signal of the event queues (an `eventfd` or a Windows event), the event peek of
  `TimeSeriesTxModel`, the message connector listener, the last connection errors and the [QTP writer](#qtp-writer)
  (`qtp::QtpWriter`)
