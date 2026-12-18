//! This sample demonstrates how to write instrument profiles to a file and read them back.
//!
//! Usage: `cargo run --bin IpfWriteSample -- [<ipf-file>]`

use std::process::ExitCode;

use dxfeed_graal::ipf::{InstrumentProfile, InstrumentProfileReader, InstrumentProfileWriter};

fn print_usage() {
    println!(
        r#"
Usage:
IpfWriteSample [<ipf-file>]

Where:
    ipf-file - Is name of the file to write; the format follows the name: *.zip, *.gz or plain text.
               The default is profiles.ipf.zip.

Examples:
    IpfWriteSample
    IpfWriteSample profiles.ipf.gz
"#
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.len() > 1 || args.first().is_some_and(|arg| arg == "--help") {
        print_usage();

        return if args.len() > 1 {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        };
    }

    let file = args.first().map_or("profiles.ipf.zip", String::as_str);

    match write_and_read(file) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");

            ExitCode::from(2)
        }
    }
}

fn write_and_read(file: &str) -> dxfeed_graal::Result<()> {
    let mut stock = InstrumentProfile::new();

    stock.instrument_type = "STOCK".into();
    stock.symbol = "TEST".into();
    stock.description = "Test stock".into();
    stock.currency = "USD".into();
    stock.set_field("MYFIELD", "a custom field")?;

    let mut currency = InstrumentProfile::new();

    currency.instrument_type = "CURRENCY".into();
    currency.symbol = "EUR/USD".into();
    currency.description = "Euro / US dollar".into();

    InstrumentProfileWriter::new().write_to_file(file, &[stock, currency])?;

    println!("Written to {file}");

    let profiles = InstrumentProfileReader::new()?.read_from_file(file)?;

    println!("Read back {} profiles:", profiles.len());

    for profile in &profiles {
        let mut line = format!("  {} {}", profile.instrument_type, profile.symbol);

        for (name, value) in profile.custom_fields.iter().filter(|(_, value)| !value.is_empty()) {
            line.push_str(&format!(" {name}={value}"));
        }

        println!("{line}");
    }

    Ok(())
}
