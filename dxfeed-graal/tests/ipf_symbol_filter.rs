//! The filter of the symbols of an instrument profile source: a local file and a loopback HTTP server.

mod support;

use std::fs::{self, File};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dxfeed_graal::Error;
use dxfeed_graal::ipf::IpfSymbolFilter;
use support::serve_http;

/// An instrument profile file of the stocks `symbols`.
fn profiles(symbols: &[&str]) -> String {
    let mut text = "#STOCK::=TYPE,SYMBOL\r\n".to_owned();
    for symbol in symbols {
        text += &format!("STOCK,{symbol}\r\n");
    }
    text + "##COMPLETE\r\n"
}

/// A file in the temporary directory, removed on drop.
struct Source(PathBuf);

impl Source {
    fn new(name: &str, symbols: &[&str]) -> Self {
        let source = Source(std::env::temp_dir().join(format!("dxfeed-graal-{}-{name}.ipf", std::process::id())));
        source.write(symbols, 1_000_000);
        source
    }

    /// Writes the stocks `symbols` with the modification time `modified`, in seconds since the Unix epoch.
    fn write(&self, symbols: &[&str], modified: u64) {
        fs::write(&self.0, profiles(symbols)).unwrap();
        let file = File::options().write(true).open(&self.0).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(modified)).unwrap();
    }

    /// The path with `/`, which needs no escape in `ipf[...]`.
    fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn now() -> i64 {
    i64::try_from(SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()).unwrap()
}

#[test]
fn a_filter_accepts_the_symbols_of_a_file() {
    let source = Source::new("accept", &["AAPL", "IBM"]);
    // On Windows the clock of Java is coarser than this one and may be some milliseconds behind it.
    let before = now() - 100;
    let filter = IpfSymbolFilter::create(&format!("ipf[{}]", source.path())).unwrap();

    assert_eq!(filter.get_number_of_symbols().unwrap(), 2);
    for (symbol, accepted) in [
        ("AAPL", true),
        ("IBM", true),
        ("AAPL{=d}", true),
        ("*", true),
        ("MSFT", false),
        ("AAP", false),
        ("", false),
    ] {
        assert_eq!(filter.accept(symbol).unwrap(), accepted, "{symbol}");
    }

    assert!(!filter.is_dynamic().unwrap());
    assert_eq!(filter.get_update_millis().unwrap(), 0);
    assert_eq!(filter.get_last_modified().unwrap(), 1_000_000_000);
    for time in [filter.get_last_loaded().unwrap(), filter.get_last_checked().unwrap()] {
        let after = now();
        assert!((before..=after).contains(&time), "{before} <= {time} <= {after}");
    }
}

/// Only the part in the brackets is a specification too; a backslash is a part of the path there.
#[test]
fn a_path_is_a_specification() {
    let source = Source::new("path", &["AAPL"]);
    let filter = IpfSymbolFilter::create(&source.0.to_string_lossy()).unwrap();
    assert!(filter.accept("AAPL").unwrap());
}

#[test]
fn an_update_reads_a_changed_file_only() {
    let source = Source::new("update", &["AAPL"]);
    let filter = IpfSymbolFilter::create(&format!("ipf[{}]", source.path())).unwrap();

    // The same modification time: an update keeps the symbols, a forced one reads the file.
    source.write(&["AAPL", "IBM"], 1_000_000);
    filter.update().unwrap();
    assert!(!filter.accept("IBM").unwrap());
    filter.force_update().unwrap();
    assert!(filter.accept("IBM").unwrap());

    source.write(&["MSFT"], 2_000_000);
    filter.update().unwrap();
    assert!(filter.accept("MSFT").unwrap());
    assert!(!filter.accept("AAPL").unwrap());
    assert_eq!(filter.get_number_of_symbols().unwrap(), 1);
    assert_eq!(filter.get_last_modified().unwrap(), 2_000_000_000);
}

#[test]
fn a_failed_update_is_an_error_and_keeps_the_symbols() {
    let source = Source::new("failed", &["AAPL"]);
    let filter = IpfSymbolFilter::create(&format!("ipf[{}]", source.path())).unwrap();
    let checked = filter.get_last_checked().unwrap();

    fs::remove_file(&source.0).unwrap();
    assert!(matches!(filter.update(), Err(Error::Java(_))));
    assert!(matches!(filter.force_update(), Err(Error::Java(_))));
    assert!(filter.accept("AAPL").unwrap());
    assert_eq!(filter.get_last_checked().unwrap(), checked);

    source.write(&["IBM"], 2_000_000);
    filter.update().unwrap();
    assert!(filter.accept("IBM").unwrap());
}

/// The users of a dynamic filter with the same specification share it; the ones of a filter without `update` do not.
#[test]
fn dynamic_filters_of_one_specification_share_their_symbols() {
    let source = Source::new("shared", &["AAPL"]);
    let dynamic = format!("ipf[{},update=1h]", source.path());
    let (first, second) = (
        IpfSymbolFilter::create(&dynamic).unwrap(),
        IpfSymbolFilter::create(&dynamic).unwrap(),
    );
    let separate = IpfSymbolFilter::create(&format!("ipf[{}]", source.path())).unwrap();
    assert!(first.is_dynamic().unwrap());
    assert_eq!(first.get_update_millis().unwrap(), 3_600_000);

    source.write(&["IBM"], 2_000_000);
    first.update().unwrap();
    assert!(second.accept("IBM").unwrap());
    assert!(!separate.accept("IBM").unwrap());
}

#[test]
fn a_filter_reads_a_url() {
    let (address, server) = serve_http(vec![
        profiles(&["AAPL"]).into_bytes(),
        profiles(&["AAPL", "IBM"]).into_bytes(),
    ]);
    let filter = IpfSymbolFilter::create(&format!("ipf[{address}/profiles.ipf]")).unwrap();
    assert_eq!(filter.get_number_of_symbols().unwrap(), 1);
    // The server tells no modification time, so an update always reads the source.
    assert_eq!(filter.get_last_modified().unwrap(), 0);

    filter.update().unwrap();
    assert_eq!(filter.get_number_of_symbols().unwrap(), 2);

    // The server has stopped: the update fails and the filter keeps its symbols.
    assert_eq!(server.join().unwrap().len(), 2);
    assert!(matches!(filter.update(), Err(Error::Java(_))));
    assert!(filter.accept("IBM").unwrap());
}

#[test]
fn a_filter_of_a_wrong_source_is_not_created() {
    let missing = std::env::temp_dir().join("dxfeed-graal-missing.ipf");
    let missing = missing.to_string_lossy().replace('\\', "/");
    let source = Source::new("wrong-option", &["AAPL"]);
    for spec in [
        format!("ipf[{missing}]"),
        format!("ipf[{},update=wrong]", source.path()),
    ] {
        assert!(matches!(IpfSymbolFilter::create(&spec), Err(Error::Java(_))), "{spec}");
    }
    assert!(matches!(
        IpfSymbolFilter::create("ipf[\0]"),
        Err(Error::InvalidArgument(_))
    ));
}

/// The specification may have a password.
#[test]
fn the_debug_text_has_no_specification() {
    let source = Source::new("debug", &["AAPL"]);
    let filter = IpfSymbolFilter::create(&format!("ipf[{},user=u,password=secret]", source.path())).unwrap();
    assert_eq!(format!("{filter:?}"), "IpfSymbolFilter { .. }");
}
