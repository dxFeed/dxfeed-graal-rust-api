//! The history endpoint without an address, at an address where nothing listens and against a loopback server; no
//! network needed.

mod support;

use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use dxfeed_graal::event::{Candle, TimeAndSale};
use dxfeed_graal::history::{Compression, Format, HistoryEndpoint};
use dxfeed_graal::{DXEndpoint, Error, Event, Role};
use support::{CountingWaker, block_on, poll_with, serve_http};

/// An address where nothing listens.
const UNREACHABLE: &str = "http://127.0.0.1:1/candledata";

#[test]
fn an_endpoint_needs_an_address() {
    let builder = HistoryEndpoint::new_builder()
        .with_user_name("demo")
        .with_password("demo");
    assert!(matches!(builder.build(), Err(Error::InvalidArgument(_))));
}

#[test]
fn a_nul_byte_in_a_setting_is_an_error() {
    let builder = HistoryEndpoint::new_builder().with_address(UNREACHABLE);
    assert!(matches!(
        builder.clone().with_auth_token("a\0b").build(),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        builder.with_address("a\0b").build(),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn an_unreachable_address_is_a_java_error() {
    let builder = HistoryEndpoint::new_builder()
        .with_address(UNREACHABLE)
        .with_user_name("demo")
        .with_password("demo");
    let endpoint = builder.build().unwrap();
    assert_refused(endpoint.get_time_series::<Candle>("IBM{=h}", 0, 1));
    assert_refused(builder.build().unwrap().get_time_series::<TimeAndSale>("IBM", 0, 1));
}

#[test]
fn an_async_request_to_an_unreachable_address_is_a_java_error() {
    let endpoint = HistoryEndpoint::new_builder()
        .with_address(UNREACHABLE)
        .build()
        .unwrap();
    assert_refused(block_on(endpoint.get_time_series_async::<Candle>("IBM{=h}", 0, 1)));
    // An invalid symbol fails on the thread of the request too.
    let invalid = block_on(endpoint.get_time_series_async::<TimeAndSale>("I\0BM", 0, 1));
    assert!(matches!(invalid, Err(Error::InvalidArgument(_))), "{invalid:?}");
}

/// The time range of the requests to the loopback service.
const FROM: i64 = 1_700_000_000_000;
const TO: i64 = FROM + 60_000;

/// An endpoint of the service at `address` that asks for an uncompressed binary tape.
fn local_endpoint(address: &str) -> HistoryEndpoint {
    HistoryEndpoint::new_builder()
        .with_address(format!("{address}/candledata"))
        .with_compression(Compression::None)
        .with_format(Format::Binary)
        .build()
        .unwrap()
}

/// What the service answers for two time and sales of IBM: a binary tape of history data, as a publisher writes it.
fn time_and_sales_tape() -> Vec<u8> {
    let file = std::env::temp_dir().join(format!("dxfeed-graal-history-{}.tape", std::process::id()));
    let endpoint = DXEndpoint::new_builder()
        .with_role(Role::Publisher)
        // Without a subscription a publisher drops its events; the wildcard subscribes the tape to everything.
        .with_property("dxfeed.wildcard.enable", "true")
        .build()
        .unwrap();
    // A tape saves raw data by default, which the parser of the endpoint gives to its ticker, stream and history
    // consumers in turn, so every event would come back three times; the service sends history data.
    endpoint
        .connect(&format!("tape:{}[format=binary,saveAs=HISTORY_DATA]", file.display()))
        .unwrap();
    let events = [(FROM, 150.0, 7.0), (FROM + 1_000, 151.0, 3.0)].map(|(time, price, size)| {
        let mut sale = TimeAndSale::new("IBM");
        sale.set_time(time);
        sale.price = price;
        sale.size = size;
        Event::TimeAndSale(sale)
    });
    endpoint.get_publisher().publish_events(&events).unwrap();
    endpoint.await_processed().unwrap();
    endpoint.close_and_await_termination().unwrap();
    let tape = std::fs::read(&file).unwrap();
    let _ = std::fs::remove_file(&file);
    tape
}

/// The symbols, prices and sizes of time and sales.
fn sales(events: &[TimeAndSale]) -> Vec<(&str, f64, f64)> {
    events.iter().map(|e| (e.symbol.as_str(), e.price, e.size)).collect()
}

#[test]
fn the_requests_return_the_events_of_the_service() {
    let tape = time_and_sales_tape();
    let (address, serve) = serve_http(vec![tape.clone(), tape]);
    let endpoint = local_endpoint(&address);
    let expected = [("IBM", 150.0, 7.0), ("IBM", 151.0, 3.0)];
    assert_eq!(
        sales(&endpoint.get_time_series::<TimeAndSale>("IBM", FROM, TO).unwrap()),
        expected
    );
    // The request keeps the endpoint: dropping it before the future is awaited does not fail the request.
    let future = endpoint.get_time_series_async::<TimeAndSale>("IBM", FROM, TO);
    drop(endpoint);
    assert_eq!(sales(&block_on(future).unwrap()), expected);
    let heads = serve.join().unwrap();
    for head in &heads {
        assert!(head.contains("records=TimeAndSale&symbols=IBM&"), "{head}");
        // The times are in the local time zone, `yyyyMMdd-HHmmss`: the request spans the minute from FROM to TO.
        assert_eq!(
            seconds_of_day(head, "stop=") - seconds_of_day(head, "start="),
            60,
            "{head}"
        );
    }
}

/// The time of day in seconds of the `yyyyMMdd-HHmmss` query parameter after `name`.
fn seconds_of_day(head: &str, name: &str) -> i64 {
    let at = head.find(name).unwrap() + name.len();
    let time = &head[at + 9..at + 15];
    let part = |range: std::ops::Range<usize>| time[range].parse::<i64>().unwrap();
    part(0..2) * 3600 + part(2..4) * 60 + part(4..6)
}

#[test]
fn a_dropped_future_leaves_its_request_to_its_thread() {
    // A server that takes connections into its backlog and never answers them.
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = local_endpoint(&format!("http://{}", server.local_addr().unwrap()));
    let waker = CountingWaker::new();
    let mut held = endpoint.get_time_series_async::<TimeAndSale>("IBM", FROM, TO);
    assert!(poll_with(&mut held, &waker).is_pending());
    assert!(!held.is_done());
    let start = Instant::now();
    drop(held);
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
    // The next request of the endpoint waits for the held one, which fails when the server goes away.
    let mut next = endpoint.get_time_series_async::<TimeAndSale>("IBM", FROM, TO);
    thread::sleep(Duration::from_millis(200));
    assert!(poll_with(&mut next, &waker).is_pending());
    drop(server);
    let result = block_on(next);
    assert!(matches!(result, Err(Error::Java(_))), "{result:?}");
}

/// Asserts that a request failed to connect, not on its arguments.
fn assert_refused<T: std::fmt::Debug>(result: dxfeed_graal::Result<T>) {
    match result {
        Err(Error::Java(e)) => assert_eq!(e.get_class_name(), "java.net.ConnectException"),
        other => panic!("expected ConnectException, got {other:?}"),
    }
}

#[test]
fn every_setting_is_accepted() {
    for (compression, format) in [(Compression::None, Format::Text), (Compression::Gzip, Format::Csv)] {
        let endpoint = HistoryEndpoint::new_builder()
            .with_address(UNREACHABLE)
            .with_auth_token("token")
            .with_compression(compression)
            .with_format(format)
            .build()
            .unwrap();
        assert_refused(endpoint.get_time_series::<Candle>("IBM{=h}", 0, 1));
    }
}

#[test]
fn the_debug_form_hides_the_secrets() {
    let builder = HistoryEndpoint::new_builder()
        .with_address("http://demo:secret-password@127.0.0.1:1/candledata?a=b@c")
        .with_user_name("demo")
        .with_password("secret-password")
        .with_auth_token("secret-token");
    let debug = format!("{builder:?}");
    assert!(debug.contains("http://***@127.0.0.1:1/candledata?a=b@c"), "{debug}");
    assert!(debug.contains("demo") && !debug.contains("secret"), "{debug}");
}
