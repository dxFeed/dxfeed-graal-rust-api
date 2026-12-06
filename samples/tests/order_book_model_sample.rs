//! OrderBookModelSample without an address: it publishes its orders to a local hub, so it runs without a connection.

use std::path::PathBuf;
use std::process::{Command, Output};

const SAMPLE: &str = env!("CARGO_BIN_EXE_OrderBookModelSample");

/// A new directory for the run whose properties point the default address at a closed loopback port: the local hub
/// must not connect anywhere.
fn run_directory(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("order-book-model-sample-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("dxfeed.system.properties"), "dxfeed.address=127.0.0.1:1\n").unwrap();
    dir
}

fn run(name: &str, args: &[&str]) -> Output {
    let dir = run_directory(name);
    let output = Command::new(SAMPLE).args(args).current_dir(&dir).output().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    output
}

/// The lines of the book, without the log of the SDK.
fn book(output: &Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.starts_with("Filter ") || line.starts_with("  "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_book_shows_the_orders_that_the_filter_chooses() {
    let output = run("default", &[]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        book(&output),
        [
            "Filter COMPOSITE: 1 buy, 0 sell",
            "  Buy 99 x 2 (COMPOSITE, DEFAULT)",
            "Filter ALL: 2 buy, 1 sell",
            "  Buy 101 x 5 (ORDER, NTV)",
            "  Buy 100 x 10 (ORDER, NTV)",
            "  Sell 102 x 7 (ORDER, NTV)",
        ]
    );
}

#[test]
fn the_lot_size_multiplies_the_sizes_of_composite_orders_and_the_depth_limits_the_orders() {
    let output = run("options", &["--filter", "ORDER", "--lot-size", "5", "--depth", "1"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        book(&output),
        [
            "Filter COMPOSITE: 1 buy, 0 sell",
            "  Buy 99 x 10 (COMPOSITE, DEFAULT)",
            "Filter ORDER: 2 buy, 1 sell",
            "  Buy 101 x 5 (ORDER, NTV)",
            "  Sell 102 x 7 (ORDER, NTV)",
        ]
    );
}

#[test]
fn a_wrong_argument_prints_the_usage() {
    for args in [
        &["--filter", "NOPE"][..],
        &["--lot-size", "0"],
        &["--depth"],
        &["--unknown", "1"],
    ] {
        let output = Command::new(SAMPLE).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("Usage:"),
            "{args:?}: {output:?}"
        );
    }
}
