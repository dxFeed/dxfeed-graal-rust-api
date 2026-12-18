//! The Diagnose tool as a child process against a publisher of the test process; the network is loopback only.
#![cfg(feature = "experimental")]

use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use dxfeed_graal::event::Quote;
use dxfeed_graal::{DXEndpoint, Role};

/// A publisher on a free local port that publishes a quote of a symbol every 50 ms until it is dropped.
struct QuotePublisher {
    endpoint: DXEndpoint,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    address: String,
}

impl QuotePublisher {
    fn start(symbol: &'static str) -> Self {
        let port = free_port();
        let endpoint = DXEndpoint::create_with_role(Role::Publisher).unwrap();
        endpoint.connect(&format!(":{port}")).unwrap();
        let publisher = endpoint.get_publisher();
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let stop = Arc::clone(&stop);
            move || {
                let mut price = 1.0;
                while !stop.load(Ordering::Relaxed) {
                    let mut quote = Quote::new(symbol);
                    quote.bid_price = price;
                    quote.set_bid_time(now_millis());
                    let _ = publisher.publish_events(&[quote.into()]);
                    price += 1.0;
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        });
        QuotePublisher {
            endpoint,
            stop,
            thread: Some(thread),
            address: format!("127.0.0.1:{port}"),
        }
    }
}

impl Drop for QuotePublisher {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = self.endpoint.close_and_await_termination();
    }
}

/// Keeps the probe listeners of [`free_port`] out of the children of the test process. On macOS the standard library
/// makes a socket and marks it close-on-exec in a second call, and `Command` spawns without closing the other
/// descriptors, so a child spawned meanwhile inherits the probe, which then goes on listening in the child after the
/// test closed its copy. Probes are made under the read lock and children are spawned under the write lock.
static SPAWNING: RwLock<()> = RwLock::new(());

/// A free port for a listener of a test. It lies below the ephemeral ranges of Windows, macOS (49152 and up) and Linux
/// (32768 and up), so the client socket of a parallel test cannot take it between this check and the bind of the
/// publisher; it is distinct within the test binary. Each address is checked on its own, since macOS lets a socket bind
/// an address next to a listener of the wildcard address of the other family; a host without IPv6 skips that check.
fn free_port() -> u16 {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    const FIRST: u32 = 20000;
    const COUNT: u32 = 12000;
    let offset = std::process::id() % 500 * 20;
    loop {
        let port = (FIRST + (offset + NEXT.fetch_add(1, Ordering::Relaxed)) % COUNT) as u16;
        let _guard = SPAWNING.read().unwrap_or_else(PoisonError::into_inner);
        if TcpListener::bind(("0.0.0.0", port)).is_ok()
            && TcpListener::bind(("127.0.0.1", port)).is_ok()
            && !TcpListener::bind(("::", port)).is_err_and(|error| error.kind() == ErrorKind::AddrInUse)
        {
            return port;
        }
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// A file in the temporary directory, removed when the test ends, whether it passes or not.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn tools(args: &[&str]) -> (Option<i32>, String) {
    let child = {
        let _guard = SPAWNING.write().unwrap_or_else(PoisonError::into_inner);
        Command::new(env!("CARGO_BIN_EXE_Tools"))
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let Output { status, stdout, stderr } = child.wait_with_output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr)
    );
    (status.code(), text)
}

#[test]
fn data_with_the_secrets_masked_and_a_report() {
    let publisher = QuotePublisher::start("DIAG");
    let address = &publisher.address;
    let report = TempFile(std::env::temp_dir().join(format!("dxfeed-graal-tools-{}-diagnose.txt", std::process::id())));
    let report_name = report.0.to_str().unwrap();
    let with_secrets = format!("{address}[user=me,password=s3cr3t]");
    let (code, out) = tools(&[
        "Diagnose",
        &with_secrets,
        "Quote",
        "DIAG",
        "--duration",
        "3",
        "-o",
        report_name,
        "-p",
        "app.secret=s3 cr3t",
    ]);
    for expected in [
        "Properties: app.secret=***\n".to_owned(),
        format!("=== Address: {address}[user=***,password=***]\n"),
        format!("  {address}: resolved to 1 IP address(es)\n"),
        "    127.0.0.1: TCP connected in ".to_owned(),
        // The SDK may report NOT_CONNECTED -> CONNECTED when the connect is fast.
        " -> CONNECTED\n".to_owned(),
        "  Quote: ".to_owned(),
        "  Quote DIAG: ".to_owned(),
        "Verdict: DATA\n".to_owned(),
        format!("The report is written to {report_name}\n"),
    ] {
        assert!(out.contains(&expected), "no {expected:?} in the output:\n{out}");
    }
    // Quotes have no event flags.
    assert!(!out.contains("    flags: "), "{out}");
    assert!(!out.contains("cr3t"), "{out}");
    assert_eq!(code, Some(0), "{out}");

    let text = std::fs::read_to_string(&report.0).unwrap();
    assert!(text.contains("Verdict: DATA\n"), "{text}");
    assert!(!text.contains("The report is written"), "{text}");
    assert!(!text.contains("s3cr3t"), "{text}");
}

#[test]
fn partial_data_and_a_comparison_exit_with_the_worst_verdict() {
    let publisher = QuotePublisher::start("DIAG");
    let address = &publisher.address;
    let (code, out) = tools(&[
        "Diagnose",
        address,
        "Quote",
        "DIAG,NONE",
        "--duration",
        "3",
        "--compare",
        "127.0.0.1:1",
    ]);
    for expected in [
        "Verdict: PARTIAL DATA\n".to_owned(),
        "  no events: Quote NONE\n".to_owned(),
        "Verdict: CANNOT CONNECT\n".to_owned(),
        "=== Comparison\n".to_owned(),
        format!("  only from {address}: Quote DIAG\n"),
        "  The verdicts differ.\n".to_owned(),
    ] {
        assert!(out.contains(&expected), "no {expected:?} in the output:\n{out}");
    }
    assert_eq!(code, Some(4), "the worst verdict:\n{out}");
}

#[test]
fn the_help_article_explains_the_verdicts() {
    let (code, out) = tools(&["Help", "Diagnose"]);
    assert!(
        out.contains("Checks the way to the data of the address and prints a verdict"),
        "{out}"
    );
    assert!(out.contains("The exit code is 0 for DATA, 2 for PARTIAL DATA"), "{out}");
    assert!(
        out.contains("  -o, --report      The file to write the report to"),
        "{out}"
    );
    assert_eq!(code, Some(0), "{out}");
}

#[test]
fn argument_errors_show_the_help_screen_and_exit_with_one() {
    for (args, expected) in [
        (
            &["Diagnose", "a", "Quote", "AAPL", "--duration", "0"][..],
            "The duration must be a whole number of seconds from 1 to 3600: 0",
        ),
        (
            &["Diagnose", "a", "Quote", "AAPL", "--duration", "3601"][..],
            "The duration must be a whole number of seconds from 1 to 3600: 3601",
        ),
        (&["Diagnose", "a", "Quote"][..], "Usage:"),
    ] {
        let (code, out) = tools(args);
        assert!(out.contains(expected), "{args:?}: no {expected:?} in:\n{out}");
        assert!(
            out.contains("Diagnose <address> <types> <symbols> [<options>]"),
            "{args:?}:\n{out}"
        );
        assert_eq!(code, Some(1), "{args:?}:\n{out}");
    }
}
