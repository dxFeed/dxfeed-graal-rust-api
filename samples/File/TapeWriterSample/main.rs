//! Usage: `cargo run --features experimental --bin TapeWriterSample -- [<address>]`
//!
//! Writes quotes to a tape file with the tape writer of the SDK: QD records written by native code, without an
//! endpoint. The default address is `TapeWriter.out.txt[format=text]`; `[format=binary]` writes a binary tape.

use dxfeed_graal::event::EventFlags;
use dxfeed_graal::tape::{self, BatchRecord, TapeRecord, TapeValue, TapeWriter};

/// Write quotes to a tape file with the tape writer.
fn main() -> dxfeed_graal::Result<()> {
    let address = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "TapeWriter.out.txt[format=text]".to_owned());
    if !tape::is_available() {
        eprintln!("The SDK library has no tape writer.");
        std::process::exit(1);
    }
    println!("Writing the {} scheme to {address}", tape::qd_version());

    // The records and the fields are those of QD: Quote, its BidPrice, AskPrice and so on.
    let quote = TapeRecord::find("Quote").expect("the scheme has the record Quote");
    let mut writer = TapeWriter::open(&address)?;
    // The numbers of the fields depend on the writer: with time=field, the default of text tapes, the fields
    // EventTime and EventSequence come first.
    let fields = writer.find_fields(quote, &["BidPrice", "BidSize", "AskPrice", "AskSize"])?;
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64);

    // A record at a time: write_record begins it, sets its fields and ends it, even when a setter fails. A field that
    // is not set is 0.
    for (symbol, bid, ask) in [("TEST1", 10.1, 10.2), ("TEST2", 17.1, 17.2)] {
        writer.write_record(quote, symbol, EventFlags::empty(), time, |writer| {
            writer.set_double(fields[0], bid)?;
            writer.set_double(fields[1], 100.0)?;
            writer.set_double(fields[2], ask)?;
            writer.set_double(fields[3], 200.0)
        })?;
    }
    // The end of a batch, as the end of one publish_events call in QD.
    writer.end_batch()?;

    // Or a batch of records: the values of the fields of the writer from 0, the raw WideDecimal of QD for the prices
    // (an integer n is n << 8 | 128).
    let mut values = vec![TapeValue::Null; fields.iter().max().map_or(0, |max| max + 1)];
    values[fields[0]] = TapeValue::Number(20 << 8 | 128);
    values[fields[2]] = TapeValue::Number(21 << 8 | 128);
    let mut record = BatchRecord::new(quote, "TEST3", &values);
    record.time_millis = time;
    writer.write_batch(&[record])?;

    // Close the writer and report the last error of the file, if any.
    writer.close()?;
    println!("Done.");
    Ok(())
}
