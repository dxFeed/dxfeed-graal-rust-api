//! Instrument profiles through handles: they stay in the SDK and give the same results as the copies; no network
//! needed.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use dxfeed_graal::ipf::live::{Generation, InstrumentProfileCollector};
use dxfeed_graal::ipf::{InstrumentProfile, InstrumentProfileHandle, InstrumentProfileReader, InstrumentProfileWriter};
use dxfeed_graal::schedule::Schedule;
use dxfeed_graal::{AuthToken, Error};

fn data(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data")
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// The day id of 2026-12-18.
const DECEMBER_18_2026: i32 = 20805;

/// The profiles of `tests/data/profiles.ipf`.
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

fn to_profiles(handles: &[impl AsRef<InstrumentProfileHandle>]) -> Vec<InstrumentProfile> {
    handles.iter().map(|h| h.as_ref().to_profile().unwrap()).collect()
}

/// `count` profiles, stocks and options in turn, some with a custom field and trading hours.
fn generated(count: usize) -> Vec<InstrumentProfile> {
    (0..count)
        .map(|i| {
            let mut profile = InstrumentProfile::new();
            if i % 2 == 0 {
                profile.instrument_type = "STOCK".into();
                profile.symbol = format!("S{i}");
                profile.description = format!("Stock number {i}");
                profile.currency = "USD".into();
                profile.icb = (i % 10_000) as i32;
                profile.multiplier = 1.0;
                profile.trading_hours = "UTC(tz=UTC;td=12345;de=+0000;0=0000+0000)".into();
            } else {
                profile.instrument_type = "OPTION".into();
                profile.symbol = format!(".S{}C{}", i - 1, i % 300);
                profile.underlying = format!("S{}", i - 1);
                profile.strike = (i % 300) as f64 + 0.5;
                profile.spc = 100.0;
                profile.expiration = DECEMBER_18_2026 + (i % 400) as i32;
                profile.option_type = "STAN".into();
            }
            if i % 3 == 0 {
                profile.custom_fields.insert("NOTE".into(), format!("note {i}"));
            }
            profile
        })
        .collect()
}

/// Reads, filters, writes and looks up schedules of `count` profiles both ways, with the times of each step.
fn both_ways(count: usize) {
    let source = generated(count);
    let bytes = InstrumentProfileWriter::new()
        .write_to_bytes("large.ipf.gz", &source)
        .unwrap();
    let reader = InstrumentProfileReader::new().unwrap();
    let writer = InstrumentProfileWriter::new();

    let start = Instant::now();
    let copies = reader.read_from_bytes(&bytes, "large.ipf.gz").unwrap();
    let read_copies = start.elapsed();
    let start = Instant::now();
    let handles = reader.read_from_bytes_as_handles(&bytes, "large.ipf.gz").unwrap();
    let read_handles = start.elapsed();
    assert_eq!(copies.len(), count);
    assert_eq!(handles.len(), count);
    assert_eq!(copies, source);
    for i in (0..count).step_by((count / 500).max(1)) {
        assert_eq!(handles[i].to_profile().unwrap(), source[i], "profile {i}");
    }

    let start = Instant::now();
    let stocks: Vec<_> = copies
        .iter()
        .filter(|p| p.instrument_type == "STOCK")
        .cloned()
        .collect();
    let written_copies = writer.write_to_bytes("stocks.ipf", &stocks).unwrap();
    let write_copies = start.elapsed();
    let start = Instant::now();
    let mut stock_handles = Vec::new();
    // References: the filter keeps the handles in `handles`.
    for handle in &handles {
        if handle.get_type().unwrap() == "STOCK" {
            stock_handles.push(handle);
        }
    }
    let written_handles = writer.write_handles_to_bytes("stocks.ipf", &stock_handles).unwrap();
    let write_handles = start.elapsed();
    assert_eq!(stock_handles.len(), count.div_ceil(2));
    assert_eq!(written_handles, written_copies);

    let start = Instant::now();
    for stock in &stocks {
        Schedule::get_instance(stock).unwrap();
    }
    let schedules_copies = start.elapsed();
    let start = Instant::now();
    for stock in &stock_handles {
        Schedule::get_instance_by_profile_handle(stock).unwrap();
    }
    let schedules_handles = start.elapsed();
    eprintln!(
        "{count} profiles, copies / handles: read {read_copies:?} / {read_handles:?}, filter and write \
         {write_copies:?} / {write_handles:?}, schedules {schedules_copies:?} / {schedules_handles:?}"
    );
}

#[test]
fn a_large_file_is_read_filtered_and_written_both_ways() {
    both_ways(20_000);
}

/// The timing of a file as large as a full dxFeed IPF: `cargo test --release --test ipf_handles -- --ignored
/// --nocapture`.
#[test]
#[ignore = "a benchmark; run it explicitly"]
fn benchmark_a_full_file() {
    both_ways(500_000);
}

#[test]
fn the_fields_of_a_handle() {
    let mut profile = InstrumentProfileHandle::new().unwrap();
    assert_eq!(profile.get_symbol().unwrap(), "");
    assert_eq!(profile.get_strike().unwrap(), 0.0);
    profile.set_type("OPTION").unwrap();
    profile.set_symbol(".AAPL261218C200").unwrap();
    profile.set_strike(200.5).unwrap();
    profile.set_icb(9572).unwrap();
    profile.set_expiration(DECEMBER_18_2026).unwrap();
    assert_eq!(profile.get_type().unwrap(), "OPTION");
    assert_eq!(profile.get_strike().unwrap(), 200.5);
    assert_eq!(profile.get_icb().unwrap(), 9572);
    assert_eq!(profile.get_expiration().unwrap(), DECEMBER_18_2026);
    assert_eq!(profile.to_string(), "OPTION .AAPL261218C200");
    assert!(format!("{profile:?}").contains(".AAPL261218C200"));
    assert!(!profile.is_removed().unwrap());

    // Fields by name, standard and custom.
    assert_eq!(profile.get_field("STRIKE").unwrap(), "200.5");
    assert_eq!(profile.get_field("EXPIRATION").unwrap(), "2026-12-18");
    assert_eq!(profile.get_field("NO_SUCH_FIELD").unwrap(), "");
    profile.set_field("LAST_TRADE", "2026-12-17").unwrap();
    assert_eq!(profile.get_last_trade().unwrap(), DECEMBER_18_2026 - 1);
    assert_eq!(profile.get_date_field("LAST_TRADE").unwrap(), DECEMBER_18_2026 - 1);
    assert_eq!(profile.get_numeric_field("STRIKE").unwrap(), 200.5);
    profile.set_numeric_field("SPC", 100.0).unwrap();
    assert_eq!(profile.get_spc().unwrap(), 100.0);
    profile.set_date_field("CUSTOM_DATE", DECEMBER_18_2026).unwrap();
    assert_eq!(profile.get_field("CUSTOM_DATE").unwrap(), "2026-12-18");
    profile.set_field("NOTE", "x").unwrap();
    let mut names = profile.get_non_empty_custom_field_names().unwrap();
    names.sort();
    assert_eq!(names, ["CUSTOM_DATE", "NOTE"]);
    assert!(matches!(profile.set_field("STRIKE", "abc"), Err(Error::Java(_))));
    assert!(matches!(profile.get_numeric_field("SYMBOL"), Err(Error::Java(_))));
    assert!(matches!(profile.set_symbol("a\0"), Err(Error::InvalidArgument(_))));

    // A copy is modified apart from its source.
    let mut copy = profile.copy().unwrap();
    copy.set_type(InstrumentProfile::REMOVED).unwrap();
    assert!(copy.is_removed().unwrap());
    assert_eq!(profile.get_type().unwrap(), "OPTION");
}

#[test]
fn handles_convert_to_and_from_profiles() {
    for profile in expected().into_iter().chain(generated(6)) {
        let handle = InstrumentProfileHandle::from_profile(&profile).unwrap();
        assert_eq!(handle.to_profile().unwrap(), profile);
    }
    let mut odd = InstrumentProfile::new();
    odd.instrument_type = "STOCK".into();
    odd.multiplier = -0.0;
    odd.spc = f64::NAN;
    odd.custom_fields.insert("EMPTY".into(), String::new());
    let back = InstrumentProfileHandle::from_profile(&odd)
        .unwrap()
        .to_profile()
        .unwrap();
    assert!(back.multiplier == 0.0 && back.multiplier.is_sign_negative());
    assert!(back.spc.is_nan());
    assert!(back.custom_fields.is_empty());
    assert_eq!(back, odd);
}

#[test]
fn the_reader_gives_handles() {
    let reader = InstrumentProfileReader::new().unwrap();
    let handles = reader.read_from_file_as_handles(&data("profiles.ipf")).unwrap();
    assert_eq!(to_profiles(&handles), expected());
    assert!(reader.was_complete().unwrap());
    let gzipped = std::fs::read(data("profiles.ipf.gz")).unwrap();
    let handles = reader.read_from_bytes_as_handles(&gzipped, "profiles.ipf.gz").unwrap();
    assert_eq!(to_profiles(&handles), expected());
    assert!(reader.read_from_bytes_as_handles(b"", "empty.ipf").unwrap().is_empty());
    assert!(matches!(
        reader.read_from_file_as_handles("no-such-file.ipf"),
        Err(Error::Java(_))
    ));
    assert!(matches!(
        reader.read_from_file_as_handles("a\0"),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn the_reader_sends_credentials_for_handles() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://127.0.0.1:{}/profiles.ipf", server.local_addr().unwrap().port());
    let serve = thread::spawn(move || {
        let mut requests = Vec::new();
        for _ in 0..2 {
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
            requests.push(String::from_utf8(request).unwrap().to_ascii_lowercase());
        }
        requests
    });
    let reader = InstrumentProfileReader::new().unwrap();
    let token = AuthToken::create_bearer_token("secret-token").unwrap();
    let by_token = reader.read_from_file_with_token_as_handles(&address, &token).unwrap();
    assert_eq!(to_profiles(&by_token), expected());
    let by_password = reader
        .read_from_file_with_credentials_as_handles(&address, "user", "pass")
        .unwrap();
    assert_eq!(to_profiles(&by_password), expected());
    let requests = serve.join().unwrap();
    assert!(
        requests[0].contains("authorization: bearer secret-token\r\n"),
        "{}",
        requests[0]
    );
    let basic = AuthToken::create_basic_token("user", "pass").unwrap();
    let basic = format!(
        "authorization: {}\r\n",
        basic.get_http_authorization().to_ascii_lowercase()
    );
    assert!(requests[1].contains(&basic), "{}", requests[1]);
}

#[test]
fn the_writer_writes_handles() {
    let writer = InstrumentProfileWriter::new();
    let handles: Vec<_> = expected()
        .iter()
        .map(|p| InstrumentProfileHandle::from_profile(p).unwrap())
        .collect();
    for name in ["profiles.ipf", "profiles.ipf.gz", "profiles.ipf.zip"] {
        assert_eq!(
            writer.write_handles_to_bytes(name, &handles).unwrap(),
            writer.write_to_bytes(name, &expected()).unwrap(),
            "{name}"
        );
    }
    let file = std::env::temp_dir()
        .join(format!("dxfeed-graal-{}-handles.ipf.zip", std::process::id()))
        .to_string_lossy()
        .into_owned();
    writer.write_handles_to_file(&file, &handles).unwrap();
    let back = InstrumentProfileReader::new().unwrap().read_from_file(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(back, expected());

    let mut out = Vec::new();
    writer.write_handles(&mut out, "profiles.ipf", &handles).unwrap();
    assert_eq!(out, writer.write_to_bytes("profiles.ipf", &expected()).unwrap());
    let empty = writer
        .write_handles_to_bytes("empty.ipf", &[] as &[InstrumentProfileHandle])
        .unwrap();
    assert_eq!(String::from_utf8(empty).unwrap(), "##COMPLETE\r\n");
    assert!(matches!(
        writer.write_handles_to_file("no-such-directory/profiles.ipf", &handles),
        Err(Error::Java(_))
    ));
}

#[test]
fn the_collector_takes_and_gives_handles() {
    let collector = InstrumentProfileCollector::new().unwrap();
    let generation = Generation::new().unwrap();
    let handles: Vec<_> = expected()
        .iter()
        .map(|p| InstrumentProfileHandle::from_profile(p).unwrap())
        .collect();
    collector
        .update_instrument_profile_handles(handles, Some(&generation))
        .unwrap();
    let handles = collector.view_as_handles().unwrap();
    let mut view = to_profiles(&handles);
    // `.AAPL261218C200` sorts before `AAPL`.
    view.sort_by(|a, b| b.symbol.cmp(&a.symbol));
    assert_eq!(view, expected());
    // The profiles of the collector go to the writer and the schedules as they are.
    let writer = InstrumentProfileWriter::new();
    let written = InstrumentProfileReader::new()
        .unwrap()
        .read_from_bytes(
            &writer.write_handles_to_bytes("view.ipf", &handles).unwrap(),
            "view.ipf",
        )
        .unwrap();
    assert_eq!(written.len(), 2);
    let stock = handles.iter().find(|p| p.get_symbol().unwrap() == "AAPL").unwrap();
    assert_eq!(format!("{stock:?}"), "CollectedInstrumentProfile(STOCK AAPL)");
    assert_eq!(
        Schedule::get_trading_venues_by_profile_handle(stock).unwrap(),
        Schedule::get_trading_venues(&stock.to_profile().unwrap()).unwrap()
    );
    drop(handles);
    let mut copies = collector.view().unwrap();
    copies.sort_by(|a, b| b.symbol.cmp(&a.symbol));
    assert_eq!(copies, expected());

    let (sender, updates) = mpsc::channel();
    collector
        .add_update_listener_as_handles(move |profiles| {
            let _ = sender.send(profiles.iter().map(|p| p.to_profile().unwrap()).collect::<Vec<_>>());
        })
        .unwrap();
    assert_eq!(updates.recv_timeout(Duration::from_secs(10)).unwrap().len(), 2);

    // A changed copy of a profile in the collector replaces it.
    let stock = collector
        .view_as_handles()
        .unwrap()
        .into_iter()
        .find(|p| p.get_symbol().unwrap() == "AAPL")
        .unwrap();
    let mut changed = stock.copy().unwrap();
    changed.set_description("Apple").unwrap();
    collector.update_instrument_profile_handle(changed).unwrap();
    let update = updates.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(update.len(), 1);
    assert_eq!(update[0].description, "Apple");
    assert_eq!(stock.get_description().unwrap(), "Apple Inc.");

    // The option keeps the generation; the stock lost it with the last update.
    collector.remove_generations([&generation]).unwrap();
    let removals = updates.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(removals.len(), 1);
    assert!(
        removals[0].is_removed() && removals[0].symbol == ".AAPL261218C200",
        "{removals:?}"
    );
    collector.update_instrument_profile_handles([], None).unwrap();
}

#[test]
fn schedules_by_handle_match_those_by_profile() {
    let mut profile = expected().remove(0);
    profile.trading_hours = "UTC(tz=UTC;td=12345;de=+0000;0=0000+0000)".into();
    let handle = InstrumentProfileHandle::from_profile(&profile).unwrap();
    let venues = Schedule::get_trading_venues(&profile).unwrap();
    assert!(!venues.is_empty());
    assert_eq!(Schedule::get_trading_venues_by_profile_handle(&handle).unwrap(), venues);
    let by_profile = Schedule::get_instance(&profile).unwrap();
    let by_handle = Schedule::get_instance_by_profile_handle(&handle).unwrap();
    assert_eq!(by_handle.get_name().unwrap(), by_profile.get_name().unwrap());
    let day = 20754;
    assert_eq!(
        by_handle.get_day_by_id(day).unwrap(),
        by_profile.get_day_by_id(day).unwrap()
    );
    let by_venue = Schedule::get_instance_by_profile_handle_with_venue(&handle, &venues[0]).unwrap();
    assert_eq!(by_venue.get_name().unwrap(), by_profile.get_name().unwrap());
    assert!(Schedule::get_instance_by_profile_handle_with_venue(&handle, "NoSuchVenue").is_err());
    let none = InstrumentProfileHandle::new().unwrap();
    assert!(
        Schedule::get_trading_venues_by_profile_handle(&none)
            .unwrap()
            .is_empty()
    );
}
