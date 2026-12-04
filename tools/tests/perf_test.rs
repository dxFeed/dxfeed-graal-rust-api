//! The PerfTest tool on a tape file written by a publisher; no network needed.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dxfeed_graal::event::Quote;
use dxfeed_graal::{DXEndpoint, Event, Role};
use regex::Regex;

/// A file in the temporary directory, removed when the test ends, whether it passes or not.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Writes a text tape with quotes of two symbols.
fn write_tape(name: &str) -> TempFile {
    let file = TempFile(std::env::temp_dir().join(format!("dxfeed-graal-tools-{}-{name}", std::process::id())));
    let _ = std::fs::remove_file(&file.0);
    let events: Vec<Event> = (0..100)
        .map(|i| {
            {
                let mut e = Quote::new(if i % 2 == 0 { "TEST1" } else { "TEST2" });
                e.bid_price = f64::from(i);
                e
            }
            .into()
        })
        .collect();
    // Without a subscription a publisher drops its events; the wildcard subscribes the tape to everything.
    let writer = DXEndpoint::new_builder()
        .with_role(Role::Publisher)
        .with_property("dxfeed.wildcard.enable", "true")
        .build()
        .unwrap();
    writer
        .connect(&format!("tape:{}[format=text]", file.0.display()))
        .unwrap();
    writer.get_publisher().publish_events(&events).unwrap();
    writer.await_processed().unwrap();
    writer.close_and_await_termination().unwrap();
    file
}

fn tools(args: &[&str]) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_Tools"))
        .args(args)
        .env("COLUMNS", "100")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    output
}

/// The lines of the output that are not log lines of the SDK.
fn lines(output: &Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.starts_with("I ") && !line.starts_with("W "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn perf_test_counts_the_events_of_a_tape() {
    let file = write_tape("perf.txt");
    let address = format!("file:{}[speed=max]", file.0.display());
    let counted = lines(&tools(&[
        "PerfTest",
        &address,
        "Quote",
        "TEST1,TEST2",
        "--force-stream",
    ]));
    assert_eq!(
        counted.first().map(String::as_str),
        Some("Parsed symbols: 2"),
        "{counted:?}"
    );
    // Each event adds one plus its event time, which a text tape does not keep.
    let hash: u64 = counted.last().unwrap().parse().unwrap();
    assert_eq!(hash, 100, "{counted:?}");

    let detached = lines(&tools(&["PerfTest", &address, "Quote", "TEST1", "--detach-listener"]));
    assert_eq!(detached.first().map(String::as_str), Some("Parsed symbols: 1"));
    assert_eq!(detached.last().map(String::as_str), Some("0"));
}

#[test]
fn perf_test_writes_csv() {
    let file = write_tape("perf-csv.txt");
    let address = format!("file:{}[speed=max]", file.0.display());
    let csv = lines(&tools(&[
        "PerfTest",
        &address,
        "Quote",
        "TEST1",
        "-p",
        "PerfTest.format=csv",
    ]));
    assert!(
        csv[0].starts_with("Timestamp,Rate of events (avg) [events/s],"),
        "{csv:?}"
    );
    assert!(
        csv[0].ends_with(
            ",Peak CPU usage [%],Isolate heap used [MByte],Isolate young GC count,Isolate full GC count,\
             Isolate young GC time [ms],Isolate full GC time [ms],Running time,Entity.Event"
        ),
        "{csv:?}"
    );
    assert_eq!(csv[1], "Parsed symbols: 1");
}

#[test]
fn perf_test_reports_the_isolate() {
    let file = write_tape("perf-isolate.txt");
    // The tape plays in a loop until the first table is out.
    let address = format!("file:{}[speed=max,cycle]", file.0.display());
    let mut child = Command::new(env!("CARGO_BIN_EXE_Tools"))
        .args(["PerfTest", &address, "Quote", "TEST1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let child = Arc::new(Mutex::new(child));
    {
        let child = Arc::clone(&child);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(60));
            let _ = child.lock().unwrap().kill();
        });
    }
    let mut isolate = Vec::new();
    for line in BufReader::new(stdout).lines() {
        let line = line.unwrap();
        if line.starts_with("  Isolate ") {
            isolate.push(line);
            if isolate.len() == 3 {
                break;
            }
        }
    }
    let mut child = child.lock().unwrap();
    let _ = child.kill();
    let _ = child.wait();
    // The Serial GC of the SDK builds gives every value; the G1 GC of the oracle-g1 variant no collections.
    assert_eq!(isolate.len(), 3, "{isolate:?}");
    let g1 = dxfeed_graal::system::get_build_info(dxfeed_graal::system::build_info::GC)
        .unwrap()
        .is_some_and(|gc| gc.contains("G1"));
    let heap = Regex::new(r"^  Isolate heap used              : [0-9]+\.[0-9]{3} \(MByte\)$").unwrap();
    let (count, time) = if g1 {
        (
            r"^  Isolate GC count \(young/full\)  : n/a / n/a$",
            r"^  Isolate GC time \(young/full\)   : n/a / n/a$",
        )
    } else {
        (
            r"^  Isolate GC count \(young/full\)  : [0-9]+ / [0-9]+$",
            r"^  Isolate GC time \(young/full\)   : [0-9]+ ms / [0-9]+ ms$",
        )
    };
    let (count, time) = (Regex::new(count).unwrap(), Regex::new(time).unwrap());
    assert!(heap.is_match(&isolate[0]), "{isolate:?}");
    assert!(count.is_match(&isolate[1]), "{isolate:?}");
    assert!(time.is_match(&isolate[2]), "{isolate:?}");
}

#[test]
fn perf_test_rejects_a_wrong_unsubscribe_time() {
    let output = Command::new(env!("CARGO_BIN_EXE_Tools"))
        .args([
            "PerfTest",
            "file:nothing",
            "Quote",
            "TEST1",
            "-p",
            "PerfTest.unsubscribeAfter=soon",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("Invalid PerfTest.unsubscribeAfter: soon"));
}
