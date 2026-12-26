//! The QTP writer of the SDK: the schemes, tapes that read back with the same events, the bytes of QD, the network
//! parts on the loopback interface and the errors.
#![cfg(feature = "experimental")]

mod support;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use dxfeed_graal::event::{EventFlags, Message, Quote, Trade};
use dxfeed_graal::qtp::{
    self, BatchRecord, CloseOutcome, PartKind, PartState, PartStatus, QtpErrorCode, QtpRecord, QtpScheme, QtpValue,
    QtpWriter, SerialType,
};
use dxfeed_graal::{DXEndpoint, Error, Event, Role};
use support::ports::free_port;

/// A file in the temporary directory, unique to this process and test.
fn temp_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dxfeed-graal-qtp-{}-{name}", std::process::id()))
}

/// The writer error of a result.
fn qtp_error<T: std::fmt::Debug>(result: dxfeed_graal::Result<T>) -> qtp::QtpError {
    match result {
        Err(Error::Qtp(error)) => error,
        other => panic!("expected an error of the writer, got {other:?}"),
    }
}

fn quote_record() -> QtpRecord {
    QtpRecord::find("Quote").unwrap()
}

fn trade_record() -> QtpRecord {
    QtpRecord::find("Trade").unwrap()
}

#[test]
fn the_scheme_lists_the_records_and_fields_of_qd() {
    assert!(qtp::is_available());
    assert!(qtp::qd_version().starts_with("QDS-"), "{}", qtp::qd_version());

    let quote = quote_record();
    assert_eq!(quote.name(), "Quote");
    assert_eq!(quote.to_string(), "Quote");
    let fields: Vec<_> = quote
        .fields()
        .map(|field| (field.name(), field.serial_type()))
        .collect();
    assert!(fields.contains(&("BidPrice", SerialType::WideDecimal)), "{fields:?}");
    assert!(fields.contains(&("BidTime", SerialType::TimeSeconds)), "{fields:?}");
    assert!(fields.contains(&("BidExchangeCode", SerialType::UtfChar)), "{fields:?}");

    assert!(QtpRecord::find("Quote&Q").is_some());

    // Message and Configuration carry serialized Java objects.
    for name in ["Message", "Configuration"] {
        let record = QtpRecord::find(name).unwrap();
        assert!(
            record
                .fields()
                .any(|field| field.serial_type() == SerialType::SerialObject),
            "{name}"
        );
    }
    assert_eq!(QtpRecord::find("NoSuchRecord"), None);
    assert_eq!(QtpRecord::find("Qu\0ote"), None);

    let all: Vec<_> = QtpRecord::all().collect();
    assert_eq!(all.len(), QtpRecord::all().len());
    assert!(all.contains(&quote) && all.contains(&trade_record()));
    assert!(all.iter().enumerate().all(|(index, record)| record.index() == index));

    for id in [0, 2, 8, 10, 24, 40, 56, 72, 88, 104, 120, 152, 249, 7] {
        assert_eq!(SerialType::from_id(id).id(), id);
    }
    assert_eq!(SerialType::from_id(7), SerialType::Other(7));
}

/// Writes a Quote of AAPL by calls and a Trade of IBM in a batch, in one batch of the tape.
fn write_quote_and_trade(writer: &mut QtpWriter, time_millis: i64) {
    let quote = quote_record();
    let fields = writer
        .find_fields(quote, &["BidPrice", "BidSize", "AskPrice", "AskSize"])
        .unwrap();
    writer
        .begin_record(quote, "AAPL", EventFlags::empty(), time_millis)
        .unwrap();
    writer.set_double(fields[0], 10.5).unwrap();
    writer.set_double(fields[1], 100.0).unwrap();
    writer.set_double(fields[2], 10.75).unwrap();
    writer.set_double(fields[3], f64::NAN).unwrap();
    writer.end_record().unwrap();

    // A batch record gives the values of the fields of the writer from 0: look up their numbers.
    let trade = trade_record();
    let names = [
        "Time",
        "Sequence",
        "ExchangeCode",
        "TradeId",
        "Price",
        "Size",
        "Tick",
        "Change",
        "DayId",
        "DayVolume",
        "DayTurnover",
        "Flags",
    ];
    let numbers = writer.find_fields(trade, &names).unwrap();
    let mut values = vec![QtpValue::Null; numbers.iter().max().unwrap() + 1];
    for (name, number) in names.iter().zip(&numbers) {
        values[*number] = match *name {
            "Price" => QtpValue::Number(wide_integer(150)),
            "Size" => QtpValue::Number(wide_integer(7)),
            // The raw WideDecimal of NaN is 0, the value of a field that is not set.
            "Change" | "DayVolume" | "DayTurnover" => QtpValue::Null,
            _ => QtpValue::Number(0),
        };
    }
    let mut record = BatchRecord::new(trade, "IBM", &values);
    record.time_millis = time_millis;
    writer.write_batch(&[record]).unwrap();
}

/// The raw WideDecimal of QD of an integer: the significand shifted left by 8 bits and the rank 128.
fn wide_integer(value: i64) -> i64 {
    (value << 8) | 128
}

/// Publishes events through a publisher endpoint with a tape connector: the tape that QD writes.
fn write_with_qd(address: &str, events: &[Event]) {
    let endpoint = DXEndpoint::new_builder()
        .with_role(Role::Publisher)
        // Without a subscription a publisher drops its events; the wildcard subscribes the tape to everything.
        .with_property("dxfeed.wildcard.enable", "true")
        .build()
        .unwrap();
    endpoint.connect(&format!("tape:{address}")).unwrap();
    endpoint.get_publisher().publish_events(events).unwrap();
    endpoint.await_processed().unwrap();
    endpoint.close_and_await_termination().unwrap();
}

/// Reads the Quotes of AAPL and the Trades of IBM of a tape file.
fn read_back(file: &Path) -> (Vec<Quote>, Vec<Trade>) {
    let reader = DXEndpoint::create_with_role(Role::StreamFeed).unwrap();
    let feed = reader.get_feed();
    let quotes = feed.create_subscription::<Quote>().unwrap();
    let trades = feed.create_subscription::<Trade>().unwrap();
    let (quote_sender, quote_receiver) = mpsc::channel();
    let (trade_sender, trade_receiver) = mpsc::channel();
    quotes
        .add_event_listener(move |events| {
            for event in events {
                let _ = quote_sender.send(event.to_owned());
            }
        })
        .unwrap();
    trades
        .add_event_listener(move |events| {
            for event in events {
                let _ = trade_sender.send(event.to_owned());
            }
        })
        .unwrap();
    quotes.add_symbols(["AAPL"]).unwrap();
    trades.add_symbols(["IBM"]).unwrap();
    reader.connect(&format!("file:{}[speed=max]", file.display())).unwrap();
    reader.await_not_connected().unwrap();
    reader.close_and_await_termination().unwrap();
    drop((quotes, trades));
    (quote_receiver.try_iter().collect(), trade_receiver.try_iter().collect())
}

fn check_read_back(address_options: &str, name: &str) {
    let file = temp_file(name);
    let mut writer = QtpWriter::open(&format!("{}{address_options}", file.display())).unwrap();
    write_quote_and_trade(&mut writer, 1_700_000_000_000);
    assert_eq!(writer.close().unwrap(), CloseOutcome::Written);
    drop(writer);

    let (quotes, trades) = read_back(&file);
    let _ = std::fs::remove_file(&file);
    assert_eq!(quotes.len(), 1, "{quotes:?}");
    assert_eq!(
        (quotes[0].bid_price, quotes[0].bid_size, quotes[0].ask_price),
        (10.5, 100.0, 10.75)
    );
    assert!(quotes[0].ask_size.is_nan());
    assert_eq!(trades.len(), 1, "{trades:?}");
    assert_eq!((trades[0].price, trades[0].size), (150.0, 7.0));
    assert!(trades[0].change.is_nan());
}

#[test]
fn a_binary_tape_reads_back_with_the_same_events() {
    check_read_back("[format=binary]", "read-back.qds");
}

#[test]
fn a_text_tape_reads_back_with_the_same_events() {
    check_read_back("[format=text]", "read-back.txt");
}

/// The events of [`write_quote_and_trade`].
fn quote_and_trade() -> [Event; 2] {
    let mut quote = Quote::new("AAPL");
    quote.bid_price = 10.5;
    quote.bid_size = 100.0;
    quote.ask_price = 10.75;
    let mut trade = Trade::new("IBM");
    trade.price = 150.0;
    trade.size = 7.0;
    [Event::Quote(quote), Event::Trade(trade)]
}

/// The tape of the writer has the bytes of the tape that QD writes for the same records in one batch.
fn check_bytes_of_qd(options: &str, name: &str, events: &[Event], write: impl FnOnce(&mut QtpWriter)) {
    let qd_file = temp_file(&format!("qd-{name}"));
    write_with_qd(&format!("{}{options}", qd_file.display()), events);
    let file = temp_file(name);
    let mut writer = QtpWriter::open(&format!("tape:{}{options}", file.display())).unwrap();
    write(&mut writer);
    writer.close().unwrap();
    let expected = std::fs::read(&qd_file).unwrap();
    let actual = std::fs::read(&file).unwrap();
    let _ = std::fs::remove_file(&qd_file);
    let _ = std::fs::remove_file(&file);
    assert!(
        actual == expected,
        "\n  writer: {:?}\n      QD: {:?}",
        String::from_utf8_lossy(&actual),
        String::from_utf8_lossy(&expected)
    );
}

#[test]
fn a_text_tape_has_the_bytes_of_qd() {
    check_bytes_of_qd("[format=text,time=none]", "bytes.txt", &quote_and_trade(), |writer| {
        write_quote_and_trade(writer, 0)
    });
}

#[test]
fn a_binary_tape_has_the_bytes_of_qd() {
    check_bytes_of_qd("[format=binary,time=none]", "bytes.qds", &quote_and_trade(), |writer| {
        write_quote_and_trade(writer, 0)
    });
}

/// The Java serialization of a short ASCII string: the magic number, the version, TC_STRING and the length.
fn java_string(text: &str) -> Vec<u8> {
    let mut bytes = vec![0xAC, 0xED, 0, 5, 0x74, 0, text.len() as u8];
    bytes.extend_from_slice(text.as_bytes());
    bytes
}

#[test]
fn a_message_has_the_bytes_of_qd() {
    let events = [Event::Message(Message::with_attachment("AAPL", "hello"))];
    let object = java_string("hello");
    let message = QtpRecord::find("Message").unwrap();
    check_bytes_of_qd("[time=none]", "message.qds", &events, |writer| {
        let field = writer.find_field(message, "Message").unwrap();
        writer
            .write_record(message, "AAPL", EventFlags::empty(), 0, |writer| {
                writer.set_bytes(field, Some(&object))
            })
            .unwrap();
    });
    check_bytes_of_qd("[time=none]", "message-batch.qds", &events, |writer| {
        let field = writer.find_field(message, "Message").unwrap();
        let mut values = vec![QtpValue::Null; field + 1];
        values[field] = QtpValue::Bytes(&object);
        writer
            .write_batch(&[BatchRecord::new(message, "AAPL", &values)])
            .unwrap();
    });

    // A text tape cannot write the record.
    let file = temp_file("message.txt");
    let mut writer = QtpWriter::open(&format!("{}[format=text]", file.display())).unwrap();
    let error = qtp_error(writer.begin_record(message, "AAPL", EventFlags::empty(), 0));
    assert_eq!(error.code(), QtpErrorCode::InvalidArgument);
    drop(writer);
    let _ = std::fs::remove_file(&file);
}

/// The scheme error of a result.
fn assert_scheme_error<T: std::fmt::Debug>(result: dxfeed_graal::Result<T>) {
    let error = qtp_error(result);
    assert_eq!(error.code(), QtpErrorCode::Scheme, "{error}");
    assert!(!error.message().is_empty());
}

#[test]
fn a_scheme_with_the_records_of_the_default_one_writes_the_same_tape() {
    let mut scheme = QtpScheme::new().unwrap();
    for record in QtpRecord::all() {
        // Nothing here writes the records with a time.
        let copy = scheme.add_record(record.name(), record.index() as i32, false).unwrap();
        assert_eq!(copy, record);
        for field in record.fields() {
            scheme.add_field(copy, field.name(), field.serial_type()).unwrap();
            if matches!(
                field.serial_type(),
                SerialType::Long | SerialType::WideDecimal | SerialType::TimeMillis
            ) {
                scheme
                    .add_field(copy, &format!("Void{}", field.name()), SerialType::Void)
                    .unwrap();
            }
        }
    }
    let files = [temp_file("default.qds"), temp_file("scheme.qds")];
    let tapes = files.clone().map(|file| {
        let address = format!("{}[time=none]", file.display());
        let mut writer = if file == files[0] {
            QtpWriter::open(&address)
        } else {
            QtpWriter::open_with_scheme(&address, &scheme)
        }
        .unwrap();
        let quote = quote_record();
        assert_eq!(writer.find_record("Quote").unwrap(), quote);
        assert_eq!(writer.record_name(quote).unwrap(), "Quote");
        assert_eq!(writer.records().len(), QtpRecord::all().len());
        assert_eq!(writer.fields(quote).unwrap(), quote.fields().collect::<Vec<_>>());
        write_quote_and_trade(&mut writer, 0);
        writer.close().unwrap();
        let tape = std::fs::read(&file).unwrap();
        let _ = std::fs::remove_file(&file);
        tape
    });
    assert!(tapes[0].len() > 100);
    assert_eq!(tapes[0], tapes[1]);
}

#[test]
fn a_scheme_of_its_own_writes_its_records() {
    let mut scheme = QtpScheme::new().unwrap();
    let file = temp_file("own-scheme.txt");
    let address = format!("{}[format=text,time=none]", file.display());
    assert_eq!(
        qtp_error(QtpWriter::open_with_scheme(&address, &scheme)).code(),
        QtpErrorCode::Open
    );

    let level = scheme.add_record("Level", 7, false).unwrap();
    scheme.add_field(level, "Price", SerialType::WideDecimal).unwrap();
    assert_scheme_error(scheme.add_field(level, "Count", SerialType::CompactInt));
    scheme.add_field(level, "VoidPrice", SerialType::Void).unwrap();
    scheme.add_field(level, "Count", SerialType::CompactInt).unwrap();
    assert_scheme_error(scheme.add_field(level, "Count", SerialType::CompactInt));
    assert_scheme_error(scheme.add_field(level, "Unknown", SerialType::Other(7)));
    assert_scheme_error(scheme.add_record("Level", 8, false));
    assert_scheme_error(scheme.add_record("Other", 7, false));
    assert!(matches!(
        scheme.add_record("Le\0vel", 9, false),
        Err(Error::InvalidArgument(_))
    ));

    let mut writer = QtpWriter::open_with_scheme(&address, &scheme).unwrap();
    drop(scheme);
    assert_eq!(writer.records().collect::<Vec<_>>(), [level]);
    assert_eq!(writer.record_name(level).unwrap(), "Level");
    let fields: Vec<_> = writer
        .fields(level)
        .unwrap()
        .iter()
        .map(|field| (field.name().to_owned(), field.serial_type()))
        .collect();
    assert_eq!(
        fields,
        [
            ("Price".to_owned(), SerialType::WideDecimal),
            ("Count".to_owned(), SerialType::CompactInt)
        ]
    );
    assert_eq!(
        qtp_error(writer.find_record("Quote")).code(),
        QtpErrorCode::InvalidArgument
    );
    // A record of the default scheme that this scheme does not have.
    let foreign = QtpRecord::all().last().unwrap();
    assert_eq!(
        qtp_error(writer.record_name(foreign)).code(),
        QtpErrorCode::InvalidArgument
    );
    assert_eq!(qtp_error(writer.fields(foreign)).code(), QtpErrorCode::InvalidArgument);
    writer
        .write_record(level, "AAPL", EventFlags::empty(), 0, |writer| {
            writer.set_double(0, 189.5)?;
            writer.set_int(1, 3)
        })
        .unwrap();
    writer.close().unwrap();
    assert_eq!(records_of_text_tape(&file), ["Level\tAAPL\t189.5\t3"]);
}

/// Polls until `check` gives a value.
fn wait_for<T>(what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Writes quotes of AAPL and MSFT until a feed that subscribes to AAPL at `address` receives one; returns the number of
/// the records written.
fn feed_an_endpoint(writer: &mut QtpWriter, part: usize, address: &str) -> u64 {
    let endpoint = DXEndpoint::create_with_role(Role::Feed).unwrap();
    let quotes = endpoint.get_feed().create_subscription::<Quote>().unwrap();
    let (sender, receiver) = mpsc::channel();
    quotes
        .add_event_listener(move |events| {
            for event in events {
                let _ = sender.send(event.to_owned());
            }
        })
        .unwrap();
    quotes.add_symbols(["AAPL"]).unwrap();
    endpoint.connect(address).unwrap();
    wait_for("the part streams", || {
        (writer.part_status(part).unwrap().state == PartState::Streaming).then_some(())
    });

    let quote = quote_record();
    let bid_price = writer.find_field(quote, "BidPrice").unwrap();
    let mut written = 0;
    // The subscription may reach the part after the handshake, and it gets no snapshot.
    let received = wait_for("a quote", || {
        for symbol in ["MSFT", "AAPL"] {
            writer
                .write_record(quote, symbol, EventFlags::empty(), 0, |writer| {
                    writer.set_double(bid_price, 10.5)
                })
                .unwrap();
            written += 1;
        }
        writer.end_batch().unwrap();
        receiver.try_recv().ok()
    });
    assert_eq!((received.symbol.as_str(), received.bid_price), ("AAPL", 10.5));
    writer.close().unwrap();
    endpoint.close_and_await_termination().unwrap();
    written
}

/// Every record written to a closed part is in one counter.
fn assert_counted(status: &PartStatus, written: u64) {
    assert_eq!(status.state, PartState::NoConnection, "{status:?}");
    assert!(status.sent > 0 && status.filtered > 0, "{status:?}");
    let counted =
        status.sent + status.filtered + status.conflated + status.dropped_no_connection + status.dropped_pressure;
    assert_eq!(counted, written, "{status:?}");
}

#[test]
fn a_listening_part_feeds_an_endpoint() {
    let mut writer = QtpWriter::open(":0").unwrap();
    assert_eq!(writer.part_count(), 1);
    let status = writer.part_status(0).unwrap();
    assert_eq!((status.kind, status.state), (PartKind::Listen, PartState::NoConnection));
    assert_ne!(status.port, 0);
    assert_eq!(writer.part_error(0).unwrap(), None);

    let written = feed_an_endpoint(&mut writer, 0, &format!("127.0.0.1:{}", status.port));
    assert_counted(&writer.part_status(0).unwrap(), written);
}

#[test]
fn a_connecting_part_feeds_an_endpoint_next_to_a_tape() {
    let file = temp_file("parts.txt");
    let port = free_port();
    // A backslash escapes the next character in a list of parts.
    let tape = file.display().to_string().replace('\\', "/");
    let mut writer = QtpWriter::open(&format!("(tape:{tape}[format=text,time=none])(127.0.0.1:{port})")).unwrap();
    assert_eq!(writer.part_count(), 2);
    let status = writer.part_status(0).unwrap();
    assert_eq!((status.kind, status.state), (PartKind::Tape, PartState::Open));
    assert_eq!(writer.part_status(1).unwrap().kind, PartKind::Connect);
    for part in [2, usize::MAX] {
        assert!(matches!(writer.part_status(part), Err(Error::InvalidArgument(_))));
        assert!(matches!(writer.part_error(part), Err(Error::InvalidArgument(_))));
    }

    // Nobody listens yet: the part tells the error and drops the records, and the calls succeed.
    let error = wait_for("a refused connection", || writer.part_error(1).unwrap());
    assert!(!error.is_empty());
    assert_eq!(writer.part_error(0).unwrap(), None);
    writer
        .write_record(quote_record(), "EARLY", EventFlags::empty(), 0, |_| Ok(()))
        .unwrap();
    assert_eq!(writer.part_status(1).unwrap().dropped_no_connection, 1);

    let written = 1 + feed_an_endpoint(&mut writer, 1, &format!(":{port}"));
    let status = writer.part_status(1).unwrap();
    assert_counted(&status, written);
    assert!(status.dropped_no_connection >= 1, "{status:?}");
    // The tape has every record.
    assert_eq!(records_of_text_tape(&file).len() as u64, written);
}

/// The names of the module `tape` still work.
#[test]
#[allow(deprecated)]
fn the_former_names_are_aliases() {
    use dxfeed_graal::tape::{self, TapeError, TapeErrorCode, TapeField, TapeRecord, TapeValue, TapeWriter};
    assert_eq!(tape::is_available(), qtp::is_available());
    let record: QtpRecord = TapeRecord::find("Quote").unwrap();
    let _field: TapeField = record.fields().next().unwrap();
    let file = temp_file("former-names.txt");
    let mut writer: QtpWriter = TapeWriter::open(&format!("{}[format=text]", file.display())).unwrap();
    writer
        .write_batch(&[tape::BatchRecord::new(record, "AAPL", &[TapeValue::Null])])
        .unwrap();
    let error: TapeError = qtp_error(writer.end_record());
    assert_eq!(error.code(), TapeErrorCode::InvalidState);
    drop(writer);
    assert_eq!(records_of_text_tape(&file).len(), 1);
}

/// The lines of a text tape without its header.
fn records_of_text_tape(file: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(file).unwrap();
    let _ = std::fs::remove_file(file);
    text.lines()
        .filter(|line| !line.starts_with('='))
        .map(str::to_owned)
        .collect()
}

#[test]
fn an_extension_compresses_the_tape() {
    let file = temp_file("quotes.qds.gz");
    let mut writer = QtpWriter::open(&file.display().to_string()).unwrap();
    write_quote_and_trade(&mut writer, 0);
    writer.close().unwrap();
    let bytes = std::fs::read(&file).unwrap();
    let _ = std::fs::remove_file(&file);
    assert!(bytes.starts_with(&[0x1F, 0x8B]), "{bytes:02X?}");
}

#[test]
fn an_address_that_the_writer_does_not_support_fails_to_open() {
    let file = temp_file("bad.qds");
    for options in ["[format=foo]", "[unknown=1]", "[compression=foo]", "~"] {
        let error = qtp_error(QtpWriter::open(&format!("{}{options}", file.display())));
        assert_eq!(error.code(), QtpErrorCode::Open, "{options}: {error}");
        assert!(!error.message().is_empty(), "{options}");
        assert!(error.to_string().starts_with("QTP writer: "), "{error}");
    }
    let missing = temp_file("no-such-dir").join("tape.qds");
    assert_eq!(
        qtp_error(QtpWriter::open(&missing.display().to_string())).code(),
        QtpErrorCode::Open
    );
    assert!(matches!(QtpWriter::open("a\0b.qds"), Err(Error::InvalidArgument(_))));
}

#[test]
fn a_failed_call_inside_a_record_fails_the_record_and_the_writer_goes_on() {
    let file = temp_file("record-errors.txt");
    let mut writer = QtpWriter::open(&format!("{}[format=text,time=none]", file.display())).unwrap();
    let quote = quote_record();
    let bid_price = writer.find_field(quote, "BidPrice").unwrap();
    assert_eq!(
        qtp_error(writer.find_field(quote, "NoSuchField")).code(),
        QtpErrorCode::InvalidArgument
    );
    let error = qtp_error(writer.find_fields(quote, &["BidPrice", "NoSuchField"]));
    assert!(error.message().contains("NoSuchField"), "{error}");

    // No record open.
    assert_eq!(
        qtp_error(writer.set_double(bid_price, 1.0)).code(),
        QtpErrorCode::InvalidState
    );
    assert_eq!(qtp_error(writer.end_record()).code(), QtpErrorCode::InvalidState);

    // A field of another serial type fails the record at its end.
    writer.begin_record(quote, "BAD", EventFlags::empty(), 0).unwrap();
    assert_eq!(
        qtp_error(writer.set_int(bid_price, 1)).code(),
        QtpErrorCode::InvalidArgument
    );
    assert_eq!(
        qtp_error(writer.set_double(usize::MAX, 1.0)).code(),
        QtpErrorCode::InvalidArgument
    );
    let error = qtp_error(writer.end_record());
    assert_eq!(error.code(), QtpErrorCode::InvalidArgument);
    assert!(error.record_errors().is_empty());
    assert_eq!(
        writer.last_error().map(|error| error.code()),
        Some(QtpErrorCode::InvalidArgument)
    );

    // A second begin fails, and so does the open record at its end.
    writer.begin_record(quote, "TWICE", EventFlags::empty(), 0).unwrap();
    assert_eq!(
        qtp_error(writer.begin_record(quote, "AGAIN", EventFlags::empty(), 0)).code(),
        QtpErrorCode::InvalidState
    );
    assert_eq!(qtp_error(writer.end_record()).code(), QtpErrorCode::InvalidState);

    writer.begin_record(quote, "GOOD", EventFlags::empty(), 0).unwrap();
    writer.set_double(bid_price, 1.5).unwrap();
    writer.end_record().unwrap();

    // write_record ends the record after a failed setter, so the next record is written.
    let error = qtp_error(writer.write_record(quote, "BAD2", EventFlags::empty(), 0, |writer| {
        writer.set_int(bid_price, 1)?;
        writer.set_double(bid_price, 2.5)
    }));
    assert_eq!(error.code(), QtpErrorCode::InvalidArgument);
    writer
        .write_record(quote, "GOOD2", EventFlags::empty(), 0, |writer| {
            writer.set_double(bid_price, 2.5)
        })
        .unwrap();
    assert_eq!(writer.close().unwrap(), CloseOutcome::Written);
    drop(writer);

    let records = records_of_text_tape(&file);
    assert_eq!(records.len(), 2, "{records:?}");
    assert!(records[0].starts_with("Quote\tGOOD\t"), "{records:?}");
    assert!(records[1].starts_with("Quote\tGOOD2\t"), "{records:?}");
}

#[test]
fn a_batch_writes_the_records_that_do_not_fail() {
    let file = temp_file("batch-errors.txt");
    let mut writer = QtpWriter::open(&format!("{}[format=text,time=none]", file.display())).unwrap();
    let quote = quote_record();
    let bid_price = writer.find_field(quote, "BidPrice").unwrap();
    let mut good = vec![QtpValue::Null; bid_price + 1];
    good[bid_price] = QtpValue::Number(wide_integer(2));
    let mut bad = good.clone();
    bad[bid_price] = QtpValue::String("2");
    let records = [
        BatchRecord::new(quote, "ONE", &good),
        BatchRecord::new(quote, "BAD", &bad),
        BatchRecord::new(quote, "TWO", &good),
    ];
    let error = qtp_error(writer.write_batch(&records));
    assert_eq!(error.code(), QtpErrorCode::InvalidArgument);
    assert_eq!(error.record_errors(), [None, Some(QtpErrorCode::InvalidArgument), None]);
    // An empty batch only ends the batch.
    writer.write_batch(&[]).unwrap();
    writer.close().unwrap();
    drop(writer);

    let records = records_of_text_tape(&file);
    let symbols: Vec<_> = records.iter().map(|line| line.split('\t').nth(1).unwrap()).collect();
    assert_eq!(symbols, ["ONE", "TWO"], "{records:?}");
}

#[test]
fn a_closed_writer_fails_its_calls_and_closes_once() {
    let file = temp_file("closed.qds");
    let mut writer = QtpWriter::open(&format!("{}[time=none]", file.display())).unwrap();
    let quote = quote_record();
    writer.begin_record(quote, "OPEN", EventFlags::empty(), 0).unwrap();
    assert_eq!(writer.close().unwrap(), CloseOutcome::RecordDiscarded);
    assert_eq!(writer.close().unwrap(), CloseOutcome::RecordDiscarded);
    assert_eq!(
        qtp_error(writer.begin_record(quote, "LATE", EventFlags::empty(), 0)).code(),
        QtpErrorCode::InvalidState
    );
    assert_eq!(qtp_error(writer.end_batch()).code(), QtpErrorCode::InvalidState);
    let error = qtp_error(writer.write_batch(&[BatchRecord::new(quote, "LATE", &[])]));
    assert_eq!(error.code(), QtpErrorCode::InvalidState);
    assert_eq!(error.record_errors(), [Some(QtpErrorCode::InvalidState)]);
    // The fields can still be found.
    assert!(writer.find_field(quote, "BidPrice").is_ok());
    drop(writer);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_empty_string_and_the_null_string_differ() {
    let file = temp_file("strings.txt");
    let mut writer = QtpWriter::open(&format!("{}[format=text,time=none]", file.display())).unwrap();
    let profile = QtpRecord::find("Profile").unwrap();
    let description = writer.find_field(profile, "Description").unwrap();
    writer.begin_record(profile, "NULL", EventFlags::empty(), 0).unwrap();
    writer.set_string(description, None).unwrap();
    writer.end_record().unwrap();
    writer.begin_record(profile, "EMPTY", EventFlags::empty(), 0).unwrap();
    writer.set_string(description, Some("")).unwrap();
    writer.end_record().unwrap();
    let mut values = vec![QtpValue::Null; description + 1];
    values[description] = QtpValue::String("");
    writer
        .write_batch(&[BatchRecord::new(profile, "BATCH-EMPTY", &values)])
        .unwrap();
    values[description] = QtpValue::Null;
    writer
        .write_batch(&[BatchRecord::new(profile, "BATCH-NULL", &values)])
        .unwrap();
    writer.begin_record(profile, "TEXT", EventFlags::empty(), 0).unwrap();
    writer.set_string(description, Some("Äpfel & Co")).unwrap();
    writer.end_record().unwrap();
    writer.close().unwrap();
    drop(writer);

    let records = records_of_text_tape(&file);
    let field = |symbol: &str| {
        let line = records
            .iter()
            .find(|line| line.split('\t').nth(1) == Some(symbol))
            .unwrap();
        line.split('\t').nth(description + 2).unwrap().to_owned()
    };
    // A text tape writes the null string as \NULL, quotes the empty string and escapes the chars beyond ASCII.
    assert_eq!(field("NULL"), r"\NULL", "{records:?}");
    assert_eq!(field("BATCH-NULL"), r"\NULL", "{records:?}");
    assert_eq!(field("EMPTY"), r#""""#, "{records:?}");
    assert_eq!(field("BATCH-EMPTY"), r#""""#, "{records:?}");
    assert_eq!(field("TEXT"), r#""\u00C4pfel & Co""#, "{records:?}");
}

#[test]
fn the_writer_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<QtpWriter>();
}
