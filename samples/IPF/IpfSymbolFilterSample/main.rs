//! This sample demonstrates how to use the symbols of an instrument profile source as a filter.
//! `cargo run --bin IpfSymbolFilterSample -- <ipf-file> <symbols>`.

use dxfeed_graal::ipf::IpfSymbolFilter;

const USAGE: &str = r#"
Usage:
IpfSymbolFilterSample <ipf-file> <symbols>

Where:
    ipf-file - Is a file or a URL of instrument profiles, or a filter such as ipf[<ipf-file>,update=1h].
    symbols  - Is comma-separated list of symbols to check.

Examples:
    IpfSymbolFilterSample https://dxfeed.s3.amazonaws.com/masterdata/ipf/demo/mux-demo.ipf.zip AAPL,IBM,UNKNOWN
"#;

fn main() -> dxfeed_graal::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [spec, symbols] = args.as_slice() else {
        println!("{USAGE}");
        return Ok(());
    };

    // Reads the source, blocking this thread.
    let filter = IpfSymbolFilter::create(spec)?;
    println!("The filter has {} symbols", filter.get_number_of_symbols()?);

    for symbol in symbols.split(',') {
        let answer = if filter.accept(symbol)? { "accepted" } else { "rejected" };
        println!("{symbol}: {answer}");
    }

    // Reads the source again if it has changed. A dynamic filter in use by a feed or an address updates on its own.
    filter.update()?;
    println!(
        "The filter has {} symbols after the update",
        filter.get_number_of_symbols()?
    );

    Ok(())
}
