//! The tape writer of the SDK: the scheme, tapes that read back with the same events, the bytes of QD and the errors.
#![cfg(feature = "experimental")]

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use dxfeed_graal::event::{EventFlags, Quote, Trade};
use dxfeed_graal::tape::{
    self, BatchRecord, CloseOutcome, SerialType, TapeErrorCode, TapeRecord, TapeValue, TapeWriter,
};
use dxfeed_graal::{DXEndpoint, Error, Event, Role};

/// A file in the temporary directory, unique to this process and test.
fn temp_file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("dxfeed-graal-tape-{}-{name}", std::process::id()))
}

/// The tape error of a result.
fn tape_error<T: std::fmt::Debug>(result: dxfeed_graal::Result<T>) -> tape::TapeError {
    match result {
        Err(Error::Tape(error)) => error,
        other => panic!("expected a tape error, got {other:?}"),
    }
}

fn quote_record() -> TapeRecord {
    TapeRecord::find("Quote").unwrap()
}

fn trade_record() -> TapeRecord {
    TapeRecord::find("Trade").unwrap()
}

#[test]
fn the_scheme_lists_the_records_and_fields_of_qd() {
    assert!(tape::is_available());
    assert!(tape::qd_version().starts_with("QDS-"), "{}", tape::qd_version());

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

    assert!(TapeRecord::find("Quote&Q").is_some());

    // Message and Configuration carry serialized Java objects: the writer does not write them.
    assert_eq!(TapeRecord::find("Message"), None);
    assert_eq!(TapeRecord::find("NoSuchRecord"), None);
    assert_eq!(TapeRecord::find("Qu\0ote"), None);

    let all: Vec<_> = TapeRecord::all().collect();
    assert_eq!(all.len(), TapeRecord::all().len());
    assert!(all.contains(&quote) && all.contains(&trade_record()));
    assert!(all.iter().enumerate().all(|(index, record)| record.index() == index));

    for id in [2, 8, 10, 24, 40, 56, 72, 88, 104, 120, 152, 7] {
        assert_eq!(SerialType::from_id(id).id(), id);
    }
    assert_eq!(SerialType::from_id(7), SerialType::Other(7));
}

/// Writes a Quote of AAPL by calls and a Trade of IBM in a batch, in one batch of the tape.
fn write_quote_and_trade(writer: &mut TapeWriter, time_millis: i64) {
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
    let mut values = vec![TapeValue::Null; numbers.iter().max().unwrap() + 1];
    for (name, number) in names.iter().zip(&numbers) {
        values[*number] = match *name {
            "Price" => TapeValue::Number(wide_integer(150)),
            "Size" => TapeValue::Number(wide_integer(7)),
            // The raw WideDecimal of NaN is 0, the value of a field that is not set.
            "Change" | "DayVolume" | "DayTurnover" => TapeValue::Null,
            _ => TapeValue::Number(0),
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

/// Publishes the same Quote and Trade through a publisher endpoint with a tape connector: the tape that QD writes.
fn write_with_qd(address: &str) {
    let endpoint = DXEndpoint::new_builder()
        .with_role(Role::Publisher)
        // Without a subscription a publisher drops its events; the wildcard subscribes the tape to everything.
        .with_property("dxfeed.wildcard.enable", "true")
        .build()
        .unwrap();
    endpoint.connect(&format!("tape:{address}")).unwrap();
    let mut quote = Quote::new("AAPL");
    quote.bid_price = 10.5;
    quote.bid_size = 100.0;
    quote.ask_price = 10.75;
    let mut trade = Trade::new("IBM");
    trade.price = 150.0;
    trade.size = 7.0;
    endpoint
        .get_publisher()
        .publish_events(&[Event::Quote(quote), Event::Trade(trade)])
        .unwrap();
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
    let mut writer = TapeWriter::open(&format!("{}{address_options}", file.display())).unwrap();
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

/// The tape of the writer has the bytes of the tape that QD writes for the same records in one batch.
fn check_bytes_of_qd(options: &str, name: &str) {
    let qd_file = temp_file(&format!("qd-{name}"));
    write_with_qd(&format!("{}{options}", qd_file.display()));
    let file = temp_file(name);
    let mut writer = TapeWriter::open(&format!("tape:{}{options}", file.display())).unwrap();
    write_quote_and_trade(&mut writer, 0);
    writer.close().unwrap();
    let expected = std::fs::read(&qd_file).unwrap();
    let actual = std::fs::read(&file).unwrap();
    let _ = std::fs::remove_file(&qd_file);
    let _ = std::fs::remove_file(&file);
    assert_same_tape(&actual, &expected);
}

/// Asserts that the tape of the writer has the bytes of the tape of QD. On some builds of the SDK, QD names the
/// versions of its other modules after its own in the header (`QDS-3.359+file-UNKNOWN`), and the writer names only its
/// own; then the tapes have the same bytes after the version and differ in front of it only in the lengths of a binary
/// header and their encodings.
fn assert_same_tape(actual: &[u8], expected: &[u8]) {
    if actual == expected {
        return;
    }
    let shown = || {
        format!(
            "\n  writer: {:?}\n      QD: {:?}",
            String::from_utf8_lossy(actual),
            String::from_utf8_lossy(expected)
        )
    };
    let version = tape::qd_version().as_bytes();
    let find = |bytes: &[u8]| bytes.windows(version.len()).position(|window| window == version);
    let (Some(at), Some(qd_at)) = (find(actual), find(expected)) else {
        panic!("a tape does not name the version of QD:{}", shown());
    };
    let tail = &actual[at + version.len()..];
    let qd_rest = &expected[qd_at + version.len()..];
    assert!(
        qd_rest.ends_with(tail),
        "the tapes differ after the version:{}",
        shown()
    );
    let suffix = &qd_rest[..qd_rest.len() - tail.len()];
    assert!(
        suffix.first() == Some(&b'+') && suffix.iter().all(|&b| b.is_ascii_graphic()),
        "the tapes differ in more than the modules of the version of QD:{}",
        shown()
    );
    // In front of the version: the same bytes from the magic DXP3 on. A binary tape has the length of the version just
    // in front of it, and the length of the header message and its type in front of the magic; the lengths may differ
    // and so may their encodings.
    let (head, qd_head) = (&actual[..at], &expected[..qd_at]);
    let differ = || {
        format!(
            "the headers differ in front of the version:\n  writer: {head:02X?}\n      QD: {qd_head:02X?}{}",
            shown()
        )
    };
    let magic = |bytes: &[u8]| bytes.windows(4).position(|window| window == b"DXP3");
    let (Some(magic_at), Some(qd_magic_at)) = (magic(head), magic(qd_head)) else {
        panic!("{}", differ());
    };
    let binary = head.last() != Some(&b'=');
    let version_length = usize::from(binary);
    assert!(
        head[magic_at..head.len() - version_length] == qd_head[qd_magic_at..qd_head.len() - version_length],
        "{}",
        differ()
    );
    if binary {
        // The type of the message, the last byte in front of the magic.
        assert!(
            magic_at > 0 && qd_magic_at > 0 && head[magic_at - 1] == qd_head[qd_magic_at - 1],
            "{}",
            differ()
        );
    } else {
        assert!(head[..magic_at] == qd_head[..qd_magic_at], "{}", differ());
    }
}

#[test]
fn a_text_tape_has_the_bytes_of_qd() {
    check_bytes_of_qd("[format=text,time=none]", "bytes.txt");
}

#[test]
fn a_binary_tape_has_the_bytes_of_qd() {
    check_bytes_of_qd("[format=binary,time=none]", "bytes.qds");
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
fn an_address_that_the_writer_does_not_support_fails_to_open() {
    let file = temp_file("bad.qds");
    for options in ["[format=foo]", "[unknown=1]", ".gz"] {
        let error = tape_error(TapeWriter::open(&format!("{}{options}", file.display())));
        assert_eq!(error.code(), TapeErrorCode::Open, "{options}: {error}");
        assert!(!error.message().is_empty(), "{options}");
        assert!(error.to_string().starts_with("tape writer: "), "{error}");
    }
    let missing = temp_file("no-such-dir").join("tape.qds");
    assert_eq!(
        tape_error(TapeWriter::open(&missing.display().to_string())).code(),
        TapeErrorCode::Open
    );
    assert!(matches!(TapeWriter::open("a\0b.qds"), Err(Error::InvalidArgument(_))));
}

#[test]
fn a_failed_call_inside_a_record_fails_the_record_and_the_writer_goes_on() {
    let file = temp_file("record-errors.txt");
    let mut writer = TapeWriter::open(&format!("{}[format=text,time=none]", file.display())).unwrap();
    let quote = quote_record();
    let bid_price = writer.find_field(quote, "BidPrice").unwrap();
    assert_eq!(
        tape_error(writer.find_field(quote, "NoSuchField")).code(),
        TapeErrorCode::InvalidArgument
    );
    let error = tape_error(writer.find_fields(quote, &["BidPrice", "NoSuchField"]));
    assert!(error.message().contains("NoSuchField"), "{error}");

    // No record open.
    assert_eq!(
        tape_error(writer.set_double(bid_price, 1.0)).code(),
        TapeErrorCode::InvalidState
    );
    assert_eq!(tape_error(writer.end_record()).code(), TapeErrorCode::InvalidState);

    // A field of another serial type fails the record at its end.
    writer.begin_record(quote, "BAD", EventFlags::empty(), 0).unwrap();
    assert_eq!(
        tape_error(writer.set_int(bid_price, 1)).code(),
        TapeErrorCode::InvalidArgument
    );
    assert_eq!(
        tape_error(writer.set_double(usize::MAX, 1.0)).code(),
        TapeErrorCode::InvalidArgument
    );
    let error = tape_error(writer.end_record());
    assert_eq!(error.code(), TapeErrorCode::InvalidArgument);
    assert!(error.record_errors().is_empty());
    assert_eq!(
        writer.last_error().map(|error| error.code()),
        Some(TapeErrorCode::InvalidArgument)
    );

    // A second begin fails, and so does the open record at its end.
    writer.begin_record(quote, "TWICE", EventFlags::empty(), 0).unwrap();
    assert_eq!(
        tape_error(writer.begin_record(quote, "AGAIN", EventFlags::empty(), 0)).code(),
        TapeErrorCode::InvalidState
    );
    assert_eq!(tape_error(writer.end_record()).code(), TapeErrorCode::InvalidState);

    writer.begin_record(quote, "GOOD", EventFlags::empty(), 0).unwrap();
    writer.set_double(bid_price, 1.5).unwrap();
    writer.end_record().unwrap();

    // write_record ends the record after a failed setter, so the next record is written.
    let error = tape_error(writer.write_record(quote, "BAD2", EventFlags::empty(), 0, |writer| {
        writer.set_int(bid_price, 1)?;
        writer.set_double(bid_price, 2.5)
    }));
    assert_eq!(error.code(), TapeErrorCode::InvalidArgument);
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
    let mut writer = TapeWriter::open(&format!("{}[format=text,time=none]", file.display())).unwrap();
    let quote = quote_record();
    let bid_price = writer.find_field(quote, "BidPrice").unwrap();
    let mut good = vec![TapeValue::Null; bid_price + 1];
    good[bid_price] = TapeValue::Number(wide_integer(2));
    let mut bad = good.clone();
    bad[bid_price] = TapeValue::String("2");
    let records = [
        BatchRecord::new(quote, "ONE", &good),
        BatchRecord::new(quote, "BAD", &bad),
        BatchRecord::new(quote, "TWO", &good),
    ];
    let error = tape_error(writer.write_batch(&records));
    assert_eq!(error.code(), TapeErrorCode::InvalidArgument);
    assert_eq!(
        error.record_errors(),
        [None, Some(TapeErrorCode::InvalidArgument), None]
    );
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
    let mut writer = TapeWriter::open(&format!("{}[time=none]", file.display())).unwrap();
    let quote = quote_record();
    writer.begin_record(quote, "OPEN", EventFlags::empty(), 0).unwrap();
    assert_eq!(writer.close().unwrap(), CloseOutcome::RecordDiscarded);
    assert_eq!(writer.close().unwrap(), CloseOutcome::RecordDiscarded);
    assert_eq!(
        tape_error(writer.begin_record(quote, "LATE", EventFlags::empty(), 0)).code(),
        TapeErrorCode::InvalidState
    );
    assert_eq!(tape_error(writer.end_batch()).code(), TapeErrorCode::InvalidState);
    let error = tape_error(writer.write_batch(&[BatchRecord::new(quote, "LATE", &[])]));
    assert_eq!(error.code(), TapeErrorCode::InvalidState);
    assert_eq!(error.record_errors(), [Some(TapeErrorCode::InvalidState)]);
    // The fields can still be found.
    assert!(writer.find_field(quote, "BidPrice").is_ok());
    drop(writer);
    let _ = std::fs::remove_file(&file);
}

#[test]
fn the_empty_string_and_the_null_string_differ() {
    let file = temp_file("strings.txt");
    let mut writer = TapeWriter::open(&format!("{}[format=text,time=none]", file.display())).unwrap();
    let profile = TapeRecord::find("Profile").unwrap();
    let description = writer.find_field(profile, "Description").unwrap();
    writer.begin_record(profile, "NULL", EventFlags::empty(), 0).unwrap();
    writer.set_string(description, None).unwrap();
    writer.end_record().unwrap();
    writer.begin_record(profile, "EMPTY", EventFlags::empty(), 0).unwrap();
    writer.set_string(description, Some("")).unwrap();
    writer.end_record().unwrap();
    let mut values = vec![TapeValue::Null; description + 1];
    values[description] = TapeValue::String("");
    writer
        .write_batch(&[BatchRecord::new(profile, "BATCH-EMPTY", &values)])
        .unwrap();
    values[description] = TapeValue::Null;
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
    assert_send::<TapeWriter>();
}
