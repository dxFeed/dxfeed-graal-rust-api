//! Instrument profiles: reading a file, fields by name, the collector and a connection to a file; no network needed.

mod support;

use std::cmp::Ordering;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::slice;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use dxfeed_graal::ipf::live::{ConnectionState, Generation, InstrumentProfileCollector, InstrumentProfileConnection};
use dxfeed_graal::ipf::{InstrumentProfile, InstrumentProfileField, InstrumentProfileType};
use dxfeed_graal::ipf::{InstrumentProfileReader, InstrumentProfileWriter};
use dxfeed_graal::{AuthToken, Error, Executor, ManualExecutor};
use support::{SilentServer, block_on, serve_http};

fn fixture() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/profiles.ipf")
        .to_string_lossy()
        .into_owned()
}

/// The day id of 2026-12-18.
const DECEMBER_18_2026: i32 = 20805;

fn expected() -> Vec<InstrumentProfile> {
    let mut stock = InstrumentProfile::new();
    stock.instrument_type = "STOCK".into();
    stock.symbol = "AAPL".into();
    stock.description = "Apple Inc.".into();
    stock.country = "US".into();
    stock.currency = "USD".into();
    stock.icb = 9572;
    stock.multiplier = 1.0;
    stock.custom_fields.insert("CUSTOM_NOTE".into(), "first".into());
    let mut option = InstrumentProfile::new();
    option.instrument_type = "OPTION".into();
    option.symbol = ".AAPL261218C200".into();
    option.description = "AAPL Dec 2026 200 Call".into();
    option.underlying = "AAPL".into();
    option.spc = 100.0;
    option.multiplier = 100.0;
    option.expiration = DECEMBER_18_2026;
    option.strike = 200.5;
    option.option_type = "STAN".into();
    vec![stock, option]
}

#[test]
fn the_reader_reads_a_file() {
    let reader = InstrumentProfileReader::new().unwrap();
    let profiles = reader.read_from_file(&fixture()).unwrap();
    assert_eq!(profiles, expected());
    assert!(reader.was_complete().unwrap());
    assert!(reader.get_last_modified().unwrap() > 0);
    assert_eq!(profiles[0].to_string(), "STOCK AAPL");
    // A file path stays as it is.
    assert_eq!(
        InstrumentProfileReader::resolve_source_url(&fixture()).unwrap(),
        fixture()
    );
    assert_eq!(
        InstrumentProfileReader::resolve_source_url("example.com:7777").unwrap(),
        "http://example.com:7777/ipf/all.ipf.gz"
    );
    assert!(matches!(reader.read_from_file("no-such-file.ipf"), Err(Error::Java(_))));
}

#[test]
fn fields_by_name() {
    let mut profile = expected().remove(1);
    assert_eq!(profile.get_field("SYMBOL").unwrap(), ".AAPL261218C200");
    assert_eq!(profile.get_field("STRIKE").unwrap(), "200.5");
    assert_eq!(profile.get_field("SPC").unwrap(), "100");
    assert_eq!(profile.get_field("ICB").unwrap(), "");
    assert_eq!(profile.get_field("EXPIRATION").unwrap(), "2026-12-18");
    assert_eq!(profile.get_field("NO_SUCH_FIELD").unwrap(), "");

    profile.set_field("LAST_TRADE", "2026-12-17").unwrap();
    assert_eq!(profile.last_trade, DECEMBER_18_2026 - 1);
    profile.set_field("SIC", "1234").unwrap();
    assert_eq!(profile.sic, 1234);
    profile.set_field("NOTE", "x").unwrap();
    assert_eq!(profile.get_field("NOTE").unwrap(), "x");
    profile.set_field("NOTE", "").unwrap();
    assert!(profile.custom_fields.is_empty());
    assert!(profile.set_field("STRIKE", "abc").is_err());
    assert_eq!(InstrumentProfile::STANDARD_FIELDS.len(), 31);
}

#[test]
fn the_collector_keeps_and_tells_the_updates() {
    let collector = InstrumentProfileCollector::new().unwrap();
    collector.update_instrument_profiles(&expected(), None).unwrap();
    let mut view = collector.view().unwrap();
    // `.AAPL261218C200` sorts before `AAPL`.
    view.sort_by(|a, b| b.symbol.cmp(&a.symbol));
    assert_eq!(view, expected());
    assert!(collector.get_last_update_time().unwrap() > 0);

    let (sender, updates) = mpsc::channel();
    let id = collector
        .add_update_listener(move |profiles| {
            let _ = sender.send(profiles.to_vec());
        })
        .unwrap();
    // A listener is told every profile first.
    let first = updates.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(first.len(), 2);

    let mut stock = expected().remove(0);
    stock.description = "Apple".into();
    collector.update_instrument_profile(&stock).unwrap();
    assert_eq!(updates.recv_timeout(Duration::from_secs(10)).unwrap(), [stock.clone()]);

    let mut removed = InstrumentProfile::new();
    removed.instrument_type = InstrumentProfile::REMOVED.into();
    removed.symbol = "AAPL".into();
    collector.update_instrument_profile(&removed).unwrap();
    let update = updates.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(update[0].is_removed());

    collector.remove_update_listener(id).unwrap();
    assert!(matches!(
        collector.remove_update_listener(id),
        Err(Error::InvalidArgument(_))
    ));
    collector.update_instrument_profile(&stock).unwrap();
    assert!(updates.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn a_connection_reads_a_file() {
    let collector = InstrumentProfileCollector::new().unwrap();
    let connection = InstrumentProfileConnection::create_connection(&fixture(), &collector).unwrap();
    assert_eq!(connection.get_address().unwrap(), fixture());
    assert_eq!(connection.to_string(), format!("IPC:{}", fixture()));
    let secured = InstrumentProfileConnection::create_connection("http://user:secret@localhost/x.ipf", &collector);
    assert_eq!(secured.unwrap().to_string(), "IPC:http://****@localhost/x.ipf");
    assert_eq!(connection.get_state().unwrap(), ConnectionState::NotConnected);
    connection.set_update_period(Duration::from_secs(30)).unwrap();
    assert_eq!(connection.get_update_period().unwrap(), Duration::from_secs(30));
    let (sender, states) = mpsc::channel();
    connection
        .add_state_change_listener(move |_, state| {
            let _ = sender.send(state);
        })
        .unwrap();

    connection.start().unwrap();
    assert!(connection.wait_until_completed(Duration::from_secs(10)).unwrap());
    assert_eq!(collector.view().unwrap().len(), 2);
    // The wait can return before the state is updated: the listener tells when it is.
    let next = || states.recv_timeout(Duration::from_secs(10)).unwrap();
    let seen: Vec<ConnectionState> = std::iter::from_fn(|| Some(next()))
        .take_while(|state| *state != ConnectionState::Completed)
        .collect();
    assert_eq!(seen, [ConnectionState::Connecting, ConnectionState::Connected]);
    assert_eq!(connection.get_state().unwrap(), ConnectionState::Completed);
    // Java records the modification time just after it reports COMPLETED.
    let deadline = Instant::now() + Duration::from_secs(10);
    while connection.get_last_modified().unwrap() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(connection.get_last_modified().unwrap() > 0);
    assert!(connection.start().is_err());

    connection.close().unwrap();
    assert_eq!(next(), ConnectionState::Closed);
    assert_eq!(ConnectionState::NotConnected.to_string(), "NOT_CONNECTED");
}

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
}

#[test]
fn the_reader_reads_bytes() {
    let reader = InstrumentProfileReader::new().unwrap();
    let plain = std::fs::read(data("profiles.ipf")).unwrap();
    assert_eq!(reader.read_from_bytes(&plain, "profiles.ipf").unwrap(), expected());
    assert!(reader.was_complete().unwrap());
    let gzipped = std::fs::read(data("profiles.ipf.gz")).unwrap();
    assert_eq!(reader.read_from_bytes(&gzipped, "profiles.ipf.gz").unwrap(), expected());
    let file = data("profiles.ipf.gz").to_string_lossy().into_owned();
    assert_eq!(reader.read_from_file(&file).unwrap(), expected());
    assert_eq!(reader.read_from_bytes(b"", "empty.ipf").unwrap(), vec![]);
    assert!(!reader.was_complete().unwrap());
    assert!(matches!(
        reader.read_from_bytes(b"", "a\0"),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn the_reader_sends_the_token() {
    let tokens = [
        AuthToken::create_bearer_token("secret-token").unwrap(),
        AuthToken::create_basic_token("user", "pass").unwrap(),
        AuthToken::create_custom_token("Basic", "not-base64").unwrap(),
        AuthToken::create_custom_token("Custom", "a b").unwrap(),
    ];
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://127.0.0.1:{}/profiles.ipf", server.local_addr().unwrap().port());
    let serve = thread::spawn(move || {
        let mut requests = Vec::new();
        for _ in 0..4 {
            let (mut stream, _) = server.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).unwrap();
                request.push(byte[0]);
            }
            let body = std::fs::read(data("profiles.ipf")).unwrap();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
            requests.push(String::from_utf8(request).unwrap());
        }
        requests
    });
    let reader = InstrumentProfileReader::new().unwrap();
    for token in &tokens {
        assert_eq!(reader.read_from_file_with_token(&address, token).unwrap(), expected());
    }
    let requests = serve.join().unwrap();
    for (token, request) in tokens.iter().zip(&requests) {
        let header = format!("authorization: {}\r\n", token.get_http_authorization());
        assert!(
            request.to_ascii_lowercase().contains(&header.to_ascii_lowercase()),
            "{request}"
        );
    }
}

#[test]
fn async_reads_read_over_http() {
    let body = std::fs::read(data("profiles.ipf")).unwrap();
    let (address, serve) = serve_http(vec![body.clone(), body.clone(), body]);
    let address = format!("{address}/profiles.ipf");
    let reader = InstrumentProfileReader::new().unwrap();
    assert_eq!(block_on(reader.read_from_file_async(&address)).unwrap(), expected());
    let read = reader.read_from_file_with_credentials_async(&address, "user", "pass");
    assert_eq!(block_on(read).unwrap(), expected());
    let token = AuthToken::create_bearer_token("secret-token").unwrap();
    // The read does not need the reader: dropping it before the future is awaited does not fail the read.
    let read = reader.read_from_file_with_token_async(&address, &token);
    drop(reader);
    assert_eq!(block_on(read).unwrap(), expected());
    let heads = serve.join().unwrap();
    let basic = AuthToken::create_basic_token("user", "pass").unwrap();
    for (head, token) in heads[1..].iter().zip([&basic, &token]) {
        let header = format!("authorization: {}\r\n", token.get_http_authorization());
        assert!(
            head.to_ascii_lowercase().contains(&header.to_ascii_lowercase()),
            "{head}"
        );
    }

    let reader = InstrumentProfileReader::new().unwrap();
    let missing = data("no-such-file.ipf");
    assert!(block_on(reader.read_from_file_async(missing.to_str().unwrap())).is_err());
    // An invalid argument is an error of the future.
    let invalid = block_on(reader.read_from_file_with_credentials_async("a", "us\0er", "pass"));
    assert!(matches!(invalid, Err(Error::InvalidArgument(_))), "{invalid:?}");
}

#[test]
fn a_dropped_async_read_closes_its_connection() {
    let server = SilentServer::new(1);
    let reader = InstrumentProfileReader::new().unwrap();
    let read = reader.read_from_file_async(&format!("{}/profiles.ipf", server.address));
    server.requested.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(!read.is_done());
    drop(read);
    server.closed.recv_timeout(Duration::from_secs(20)).unwrap();
}

/// Another request would take a connection that stays open after the read, and the cancel of the read could then close
/// the connection of that request.
#[test]
fn an_async_read_closes_its_connection_to_a_server_that_keeps_it() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://127.0.0.1:{}/profiles.ipf", server.local_addr().unwrap().port());
    let serve = thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let mut request = Vec::new();
        let mut byte = [0];
        while !request.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        let body = std::fs::read(data("profiles.ipf")).unwrap();
        // Without the header "Connection", so the client decides whether the connection stays open.
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(&body).unwrap();
        // Java closes an idle connection that it keeps after 5 seconds.
        stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        stream.read(&mut byte)
    });
    let reader = InstrumentProfileReader::new().unwrap();
    assert_eq!(block_on(reader.read_from_file_async(&address)).unwrap(), expected());
    let end = serve.join().unwrap();
    assert!(matches!(end, Ok(0)), "the connection is open: {end:?}");
}

#[test]
fn an_async_read_has_its_timeouts() {
    let server = SilentServer::new(1);
    let reader = InstrumentProfileReader::new()
        .unwrap()
        .with_async_timeouts(Duration::from_secs(5), Duration::from_millis(300));
    let start = Instant::now();
    match block_on(reader.read_from_file_async(&format!("{}/profiles.ipf", server.address))) {
        Err(Error::Java(e)) => assert_eq!(e.get_class_name(), "java.net.SocketTimeoutException"),
        other => panic!("expected SocketTimeoutException, got {other:?}"),
    }
    // The default timeout is a minute.
    assert!(start.elapsed() < Duration::from_secs(20), "{:?}", start.elapsed());
}

#[test]
fn fields_are_enumerated_as_in_java() {
    assert_eq!(InstrumentProfileField::ALL.len(), 31);
    let names: Vec<_> = InstrumentProfileField::ALL.iter().map(|f| f.to_string()).collect();
    assert_eq!(names, InstrumentProfile::STANDARD_FIELDS);
    assert_eq!(
        InstrumentProfileField::find("LOCAL_SYMBOL"),
        Some(InstrumentProfileField::LocalSymbol)
    );
    assert_eq!(InstrumentProfileField::find("local_symbol"), None);
    assert_eq!(
        "LAST_TRADE".parse::<InstrumentProfileField>().unwrap(),
        InstrumentProfileField::LastTrade
    );
    assert!(matches!(
        "NOPE".parse::<InstrumentProfileField>(),
        Err(Error::InvalidArgument(_))
    ));
    let numeric: Vec<_> = InstrumentProfileField::ALL
        .iter()
        .filter(|f| f.is_numeric_field())
        .map(|f| f.get_name())
        .collect();
    assert_eq!(
        numeric,
        ["ICB", "SIC", "MULTIPLIER", "SPC", "EXPIRATION", "LAST_TRADE", "STRIKE"]
    );

    let mut profile = expected().remove(1);
    let strike = InstrumentProfileField::Strike;
    assert_eq!(strike.get_field(&profile).unwrap(), "200.5");
    assert_eq!(strike.get_numeric_field(&profile).unwrap(), 200.5);
    strike.set_numeric_field(&mut profile, 1.5).unwrap();
    assert_eq!(profile.get_field("STRIKE").unwrap(), "1.5");
    InstrumentProfileField::Icb
        .set_numeric_field(&mut profile, 3.9)
        .unwrap();
    assert_eq!(profile.icb, 3);
    InstrumentProfileField::Symbol.set_field(&mut profile, "X").unwrap();
    assert_eq!(profile.symbol, "X");
    assert!(matches!(
        InstrumentProfileField::Symbol.get_numeric_field(&profile),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn numeric_and_date_fields_by_name() {
    let mut profile = expected().remove(1);
    profile.set_numeric_field("STRIKE", 1.5).unwrap();
    assert_eq!(profile.get_field("STRIKE").unwrap(), "1.5");
    assert_eq!(
        profile.get_numeric_field("EXPIRATION").unwrap(),
        f64::from(DECEMBER_18_2026)
    );
    assert_eq!(profile.get_date_field("EXPIRATION").unwrap(), DECEMBER_18_2026);
    assert_eq!(profile.get_date_field("STRIKE").unwrap(), 1);
    profile.set_date_field("LAST_TRADE", DECEMBER_18_2026).unwrap();
    assert_eq!(profile.last_trade, DECEMBER_18_2026);
    assert!(matches!(
        profile.set_numeric_field("SYMBOL", 1.0),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        profile.get_date_field("SYMBOL"),
        Err(Error::InvalidArgument(_))
    ));

    profile.set_numeric_field("CUSTOM_NUMBER", 2.5).unwrap();
    assert_eq!(profile.get_field("CUSTOM_NUMBER").unwrap(), "2.5");
    assert_eq!(profile.get_numeric_field("CUSTOM_NUMBER").unwrap(), 2.5);
    profile.set_date_field("CUSTOM_DATE", DECEMBER_18_2026).unwrap();
    assert_eq!(profile.get_field("CUSTOM_DATE").unwrap(), "2026-12-18");
    assert_eq!(
        profile.get_numeric_field("CUSTOM_DATE").unwrap(),
        f64::from(DECEMBER_18_2026)
    );
    assert_eq!(profile.get_date_field("CUSTOM_DATE").unwrap(), DECEMBER_18_2026);
    assert_eq!(profile.get_numeric_field("NOT_SET").unwrap(), 0.0);
    assert_eq!(profile.get_date_field("NOT_SET").unwrap(), 0);
    profile.set_numeric_field("CUSTOM_NUMBER", 0.0).unwrap();
    assert!(!profile.custom_fields.contains_key("CUSTOM_NUMBER"));
    profile.set_field("CUSTOM_TEXT", "abc").unwrap();
    assert!(profile.get_numeric_field("CUSTOM_TEXT").is_err());

    let day = InstrumentProfileField::parse_date("2026-10-31").unwrap();
    assert_eq!(InstrumentProfileField::format_date(day).unwrap(), "2026-10-31");
    assert_eq!(InstrumentProfileField::format_date(0).unwrap(), "");
    assert_eq!(InstrumentProfileField::parse_date("").unwrap(), 0);
    assert_eq!(InstrumentProfileField::format_number(0.5).unwrap(), "0.5");
    assert_eq!(InstrumentProfileField::format_number(0.0).unwrap(), "");
    assert_eq!(InstrumentProfileField::parse_number("100").unwrap(), 100.0);
    assert!(matches!(InstrumentProfileField::parse_number("x"), Err(Error::Java(_))));
}

#[test]
fn types_and_profiles_sort_as_in_java() {
    assert_eq!(InstrumentProfileType::ALL.len(), 17);
    assert_eq!(
        InstrumentProfileType::find("MUTUAL_FUND"),
        Some(InstrumentProfileType::MutualFund)
    );
    assert_eq!(InstrumentProfileType::Removed.to_string(), InstrumentProfile::REMOVED);
    assert_eq!(
        "ETF".parse::<InstrumentProfileType>().unwrap(),
        InstrumentProfileType::Etf
    );
    assert!(matches!(
        "etf".parse::<InstrumentProfileType>(),
        Err(Error::InvalidArgument(_))
    ));
    let compare = InstrumentProfileType::compare_types;
    assert_eq!(compare("STOCK", "OPTION"), Ordering::Less);
    assert_eq!(compare("ZZZ", "REMOVED"), Ordering::Greater);
    assert_eq!(compare("AAA", "BBB"), Ordering::Less);
    assert_eq!(compare("FOREX", "FOREX"), Ordering::Equal);

    let profile = |instrument_type: &str, symbol: &str, underlying: &str, strike: f64| {
        let mut e = InstrumentProfile::new();
        e.instrument_type = instrument_type.into();
        e.symbol = symbol.into();
        e.underlying = underlying.into();
        e.strike = strike;
        e
    };
    let mut profiles = [
        profile("CUSTOM", "C", "", 0.0),
        profile("OPTION", "O2", "AAPL", 200.0),
        profile("OPTION", "O3", "MSFT", 100.0),
        profile("OPTION", "O1", "AAPL", 100.0),
        profile("STOCK", "B", "", 0.0),
        profile("STOCK", "A", "", 0.0),
    ];
    profiles.sort_by(InstrumentProfile::compare_to);
    let symbols: Vec<_> = profiles.iter().map(|p| p.symbol.as_str()).collect();
    assert_eq!(symbols, ["A", "B", "O1", "O2", "O3", "C"]);
    let mut described = profiles[0].clone();
    described.description = "other".into();
    assert_eq!(described.compare_to(&profiles[0]), Ordering::Equal);
}

/// The symbols of the profiles in the collector that are not removed, sorted.
fn present(collector: &InstrumentProfileCollector) -> Vec<String> {
    let mut symbols: Vec<_> = collector
        .view()
        .unwrap()
        .into_iter()
        .filter(|p| !p.is_removed())
        .map(|p| p.symbol)
        .collect();
    symbols.sort();
    symbols
}

#[test]
fn generations_are_removed_together() {
    let (a, b) = (Generation::new().unwrap(), Generation::new().unwrap());
    assert_ne!(a, b);
    assert_eq!(a, a.clone());

    let collector = InstrumentProfileCollector::new().unwrap();
    let [stock, option] = <[InstrumentProfile; 2]>::try_from(expected()).unwrap();
    let mut untagged = InstrumentProfile::new();
    untagged.instrument_type = "STOCK".into();
    untagged.symbol = "MSFT".into();
    collector
        .update_instrument_profiles(slice::from_ref(&stock), Some(&a))
        .unwrap();
    collector
        .update_instrument_profiles(slice::from_ref(&option), Some(&b))
        .unwrap();
    collector.update_instrument_profiles(&[untagged], None).unwrap();
    let (sender, updates) = mpsc::channel();
    collector
        .add_update_listener(move |profiles| {
            let _ = sender.send(profiles.to_vec());
        })
        .unwrap();
    assert_eq!(updates.recv_timeout(Duration::from_secs(10)).unwrap().len(), 3);

    collector.remove_generations([&a]).unwrap();
    let removals = updates.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(removals.len(), 1);
    assert!(
        removals[0].is_removed() && removals[0].symbol == stock.symbol,
        "{removals:?}"
    );
    assert_eq!(present(&collector), [option.symbol.as_str(), "MSFT"]);

    // An equal update only takes the new tag, so the generation `b` no longer has the option.
    collector
        .update_instrument_profiles(slice::from_ref(&option), None)
        .unwrap();
    collector.remove_generations(&[b]).unwrap();
    collector.remove_generations(&[]).unwrap();
    assert_eq!(present(&collector), [option.symbol.as_str(), "MSFT"]);
    assert!(updates.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn the_collector_calls_listeners_on_its_executor() {
    let collector = InstrumentProfileCollector::new().unwrap();
    let own = collector.get_executor().unwrap();
    let manual = ManualExecutor::new().unwrap();
    collector.set_executor(&manual).unwrap();
    let (sender, updates) = mpsc::channel();
    collector
        .add_update_listener(move |profiles| {
            let _ = sender.send((thread::current().id(), profiles.len()));
        })
        .unwrap();
    collector.update_instrument_profiles(&expected(), None).unwrap();
    assert!(updates.recv_timeout(Duration::from_millis(300)).is_err());
    manual.process_all_pending().unwrap();
    let calls: Vec<_> = updates.try_iter().collect();
    assert!(calls.iter().any(|&(_, count)| count == 2), "{calls:?}");
    assert!(calls.iter().all(|&(id, _)| id == thread::current().id()), "{calls:?}");

    let pool = Executor::new_fixed_thread_pool(1, "ipf-listeners").unwrap();
    collector.set_executor(&pool).unwrap();
    let mut stock = expected().remove(0);
    stock.description = "Apple".into();
    collector.update_instrument_profile(&stock).unwrap();
    let (id, count) = updates.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(count, 1);
    assert_ne!(id, thread::current().id());

    collector.set_executor(&own).unwrap();
    stock.description = "Apple Inc.".into();
    collector.update_instrument_profile(&stock).unwrap();
    let (own_id, count) = updates.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(count, 1);
    assert_ne!(own_id, thread::current().id());
    assert_ne!(own_id, id);
}

/// A path in the temporary directory for a file of this test process.
fn temporary(name: &str) -> String {
    std::env::temp_dir()
        .join(format!("dxfeed-graal-{}-{name}", std::process::id()))
        .to_string_lossy()
        .into_owned()
}

/// Plain text is the format that Java composes: the headers of all types first, then the profiles and the end tag;
/// the lines end with `\r\n` on every platform.
#[test]
fn the_writer_writes_the_format() {
    let bytes = InstrumentProfileWriter::new()
        .write_to_bytes("profiles.ipf", &expected())
        .unwrap();
    let lines = [
        "#OPTION::=TYPE,SYMBOL,DESCRIPTION,MULTIPLIER,UNDERLYING,SPC,EXPIRATION,STRIKE,OPTION_TYPE",
        "#STOCK::=TYPE,SYMBOL,DESCRIPTION,COUNTRY,CURRENCY,ICB,MULTIPLIER,CUSTOM_NOTE",
        "STOCK,AAPL,Apple Inc.,US,USD,9572,1,first",
        "OPTION,.AAPL261218C200,AAPL Dec 2026 200 Call,100,AAPL,100,2026-12-18,200.5,STAN",
        "##COMPLETE",
    ];
    assert_eq!(String::from_utf8(bytes).unwrap(), lines.join("\r\n") + "\r\n");
    let empty = InstrumentProfileWriter::new().write_to_bytes("empty.ipf", &[]).unwrap();
    assert_eq!(String::from_utf8(empty).unwrap(), "##COMPLETE\r\n");
}

/// Files written with each compression are read back as the same profiles.
#[test]
fn written_files_are_read_back() {
    let writer = InstrumentProfileWriter::new();
    let reader = InstrumentProfileReader::new().unwrap();
    for name in ["round-trip.ipf", "round-trip.ipf.gz", "round-trip.ipf.ZIP"] {
        let file = temporary(name);
        writer.write_to_file(&file, &expected()).unwrap();
        assert_eq!(reader.read_from_file(&file).unwrap(), expected(), "{name}");
        assert!(reader.was_complete().unwrap(), "{name}");
        let _ = std::fs::remove_file(&file);
    }
}

/// The name selects gzip or zip bytes, which the reader unpacks.
#[test]
fn the_name_selects_the_compression() {
    let writer = InstrumentProfileWriter::new();
    let reader = InstrumentProfileReader::new().unwrap();
    let gzipped = writer.write_to_bytes("profiles.ipf.gz", &expected()).unwrap();
    assert_eq!(gzipped[..2], [0x1f, 0x8b]);
    assert_eq!(reader.read_from_bytes(&gzipped, "profiles.ipf.gz").unwrap(), expected());
    let zipped = writer.write_to_bytes("dir/profiles.ipf.zip", &expected()).unwrap();
    assert_eq!(zipped[..2], *b"PK");
    assert_eq!(reader.read_from_bytes(&zipped, "profiles.ipf.zip").unwrap(), expected());
    assert_eq!(zip_entry(&zipped), b"profiles.ipf");

    // Any case of the letters, a directory after a backslash, and an entry whose name selects gzip in turn.
    let gzipped = writer.write_to_bytes("PROFILES.IPF.GZ", &expected()).unwrap();
    assert_eq!(gzipped[..2], [0x1f, 0x8b]);
    let zipped = writer.write_to_bytes(r"dir\profiles.ipf.gz.Zip", &expected()).unwrap();
    assert_eq!(zip_entry(&zipped), b"profiles.ipf.gz");
    // As in Java, the reader takes the entry of zip data for plain text, so it cannot read gzip data in a zip entry.
    assert!(matches!(
        reader.read_from_bytes(&zipped, "profiles.ipf.gz.zip"),
        Err(Error::Java(e)) if e.get_class_name() == "com.dxfeed.ipf.InstrumentProfileFormatException"
    ));
}

/// The name of the first entry of zip data, from its local file header.
fn zip_entry(zipped: &[u8]) -> &[u8] {
    &zipped[30..30 + usize::from(u16::from_le_bytes([zipped[26], zipped[27]]))]
}

/// An existing file is overwritten, also by shorter data.
#[test]
fn an_existing_file_is_overwritten() {
    let writer = InstrumentProfileWriter::new();
    let file = temporary("overwritten.ipf");
    writer.write_to_file(&file, &expected()).unwrap();
    writer.write_to_file(&file, &[]).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let _ = std::fs::remove_file(&file);
    assert_eq!(text.trim_end(), "##COMPLETE");
}

/// The `Write` method writes the bytes of `write_to_bytes`, and an error of the output is `Error::Io`.
#[test]
fn the_writer_writes_to_a_stream() {
    let writer = InstrumentProfileWriter::new();
    let mut out = Vec::new();
    writer.write(&mut out, "profiles.ipf.gz", &expected()).unwrap();
    assert_eq!(out, writer.write_to_bytes("profiles.ipf.gz", &expected()).unwrap());

    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("broken"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    match writer.write(&mut Broken, "profiles.ipf", &expected()) {
        Err(error @ Error::Io(_)) => {
            assert_eq!(error.to_string(), "the output failed");
            assert_eq!(std::error::Error::source(&error).unwrap().to_string(), "broken");
        }
        other => panic!("expected an I/O error, got {other:?}"),
    }
}

/// A custom field with an empty value is not written.
#[test]
fn empty_custom_fields_are_not_written() {
    let mut profile = InstrumentProfile::new();
    profile.instrument_type = "STOCK".into();
    profile.symbol = "IBM".into();
    profile.custom_fields.insert("CUSTOM_EMPTY".into(), String::new());
    profile.custom_fields.insert("CUSTOM_NOTE".into(), "kept".into());
    let bytes = InstrumentProfileWriter::new()
        .write_to_bytes("custom.ipf", slice::from_ref(&profile))
        .unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(!text.contains("CUSTOM_EMPTY"), "{text}");
    let read = InstrumentProfileReader::new()
        .unwrap()
        .read_from_bytes(text.as_bytes(), "custom.ipf")
        .unwrap();
    assert_eq!(read, [profile]);
}

/// A file in a missing directory is a `FileNotFoundException`; a NUL byte is an invalid argument.
#[test]
fn the_writer_reports_bad_files() {
    let writer = InstrumentProfileWriter::new();
    let file = temporary("missing-directory/profiles.ipf");
    match writer.write_to_file(&file, &expected()) {
        Err(Error::Java(e)) => assert_eq!(e.get_class_name(), "java.io.FileNotFoundException"),
        other => panic!("expected a Java exception, got {other:?}"),
    }
    assert!(matches!(
        writer.write_to_file("a\0b", &[]),
        Err(Error::InvalidArgument(_))
    ));
    assert!(matches!(
        writer.write_to_bytes("a\0b", &[]),
        Err(Error::InvalidArgument(_))
    ));
}
