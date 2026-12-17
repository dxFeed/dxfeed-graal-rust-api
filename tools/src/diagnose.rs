//! The Diagnose tool: checks the way to the data of an address step by step and prints a report with a verdict, as the
//! Diagnose tools of the C++ and Go APIs do.

mod address;
mod probe;
mod verdict;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dxfeed_graal::event::EventFlags;
use dxfeed_graal::event::{NuamTrade, Quote, Trade, TradeETH};
use dxfeed_graal::{
    ConnectionError, ConnectionErrorCategory, DXEndpoint, DXFeedSubscription, Event, EventRef, MessageConnector, Role,
    State, Symbol, TimeFormat, system,
};

use crate::args::{self, Arg, Parsed, optional, required};
use crate::console;
use crate::help::Info;
use dxfeed_graal::redact::{redact, redact_arguments};

use self::verdict::{Kind, LastError, Pair, Verdict};

pub const INFO: Info = Info {
    name: "Diagnose",
    short_description: "Checks the way to the data of an address, step by step.",
    description: "
Checks the way to the data of the address and prints a verdict: the versions (API, Graal Native SDK, QD, platform),
DNS and a TCP connect to each IP address of each host, the states of the endpoint with their times and the connection
errors, the first events of each type, their flags, the number of events per type, the time of the last event per
symbol and the receive time minus the event time.
The verdict is DATA, PARTIAL DATA, CONNECTED, NO DATA, CANNOT CONNECT or CANNOT RESOLVE, with a hint.
The exit code is 0 for DATA, 2 for PARTIAL DATA, 3 for CONNECTED, NO DATA, 4 for CANNOT CONNECT, 5 for CANNOT RESOLVE
and 1 for an error; with --compare it is the worse of the two.
--compare diagnoses the second address after the first one (the run takes twice as long) and compares them.
--report writes the same text to a file. Logins, passwords and tokens are hidden in the output and in the file.
",
    usage: &["Diagnose <address> <types> <symbols> [<options>]"],
    additional_info: &["Example: Diagnose demo.dxfeed.com:7300 Quote,Trade AAPL,IBM --report diagnose.txt"],
    args: &[
        required(Arg::Address),
        required(Arg::Types),
        required(Arg::Symbols),
        optional(Arg::Compare),
        optional(Arg::Duration),
        optional(Arg::Report),
        optional(Arg::Properties),
        optional(Arg::Help),
    ],
};

/// The default and the greatest time to collect the events of an address, in seconds.
const DEFAULT_DURATION: u64 = 10;
const MAX_DURATION: u64 = 3600;
/// The number of the first events of a type that the report shows.
const FIRST_EVENTS: usize = 5;
/// The number of the pairs received from one address only that a comparison lists.
const ONLY_FROM_LIMIT: usize = 20;
/// The flags of the indexed events that the report counts, with their names.
const FLAGS: [(EventFlags, &str); 4] = [
    (EventFlags::SNAPSHOT_BEGIN, "SNAPSHOT_BEGIN"),
    (EventFlags::SNAPSHOT_END, "SNAPSHOT_END"),
    (EventFlags::TX_PENDING, "TX_PENDING"),
    (EventFlags::REMOVE_EVENT, "REMOVE_EVENT"),
];

/// Parses `--duration`: a whole number of seconds from 1 to 3600; `None` is the default.
fn duration(value: Option<&str>) -> Result<u64, String> {
    let Some(value) = value else {
        return Ok(DEFAULT_DURATION);
    };
    match value.parse::<u64>() {
        Ok(seconds @ 1..=MAX_DURATION) => Ok(seconds),
        _ => Err(format!(
            "The duration must be a whole number of seconds from 1 to {MAX_DURATION}: {value}"
        )),
    }
}

/// Checks the options beyond their names: the duration, also one without its value.
pub fn check(args: &Parsed) -> Result<(), String> {
    if args.get(Arg::Duration).is_none() && args.rest.iter().any(|token| token == "--duration") {
        return duration(Some("no value")).map(drop);
    }
    duration(args.get(Arg::Duration)).map(drop)
}

/// Runs the diagnosis and returns the exit code of the worst verdict. An error has its secrets masked: it may quote the
/// address or a property.
pub fn run(args: &Parsed) -> Result<u8, Box<dyn Error>> {
    diagnose(args).map_err(|error| redact(&error.to_string()).into())
}

fn diagnose(args: &Parsed) -> Result<u8, Box<dyn Error>> {
    let properties = args::parse_properties(args.get(Arg::Properties));
    for (key, value) in &properties {
        system::set_property(key, value)?;
    }
    let mut types = args::event_types(args.get(Arg::Types))?;
    types.sort_by_key(|t| t.get_name());
    let symbols = args::symbols(args.get(Arg::Symbols))?;
    let diagnosis = Diagnosis {
        printer: Arc::new(Printer::default()),
        duration: Duration::from_secs(duration(args.get(Arg::Duration))?),
        properties,
        types: types.iter().map(|t| t.get_name().to_owned()).collect(),
        event_types: types,
        symbol_names: symbols.iter().map(symbol_name).collect(),
        symbols,
    };
    let p = &diagnosis.printer;
    let address = args.get(Arg::Address).unwrap_or_default();
    p.line(format!(
        "Diagnose {address} {} {}",
        args.get(Arg::Types).unwrap_or_default(),
        args.get(Arg::Symbols).unwrap_or_default()
    ));
    p.line(format!("Duration: {} s per address", diagnosis.duration.as_secs()));
    if let Some(properties) = args.get(Arg::Properties) {
        // A property is masked whole, blanks included, before the line is masked as a text.
        let properties = redact_arguments(&properties.split(',').collect::<Vec<_>>()).join(",");
        p.line(format!("Properties: {properties}"));
    }
    p.line(format!("dxFeed Graal Rust API: {}", env!("CARGO_PKG_VERSION")));
    let sdk = system::get_version().unwrap_or_else(|_| dxfeed_graal_sys::SDK_VERSION.to_owned());
    p.line(format!("Graal Native SDK: {sdk}"));
    if let Ok(Some(qd)) = system::get_build_info(system::build_info::QD_VERSION) {
        p.line(format!("QD: {qd}"));
    }
    let processors = std::thread::available_parallelism().map_or(0, |n| n.get());
    p.line(format!(
        "Platform: {}/{}, {processors} processors",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));

    let mut results = vec![diagnosis.address(address)?];
    if let Some(second) = args.get(Arg::Compare) {
        results.push(diagnosis.address(second)?);
        diagnosis.comparison(&results[0], &results[1]);
    }
    let worst = results
        .iter()
        .map(|result| result.verdict.kind)
        .max()
        .unwrap_or(Kind::Data);
    if let Some(file) = args.get(Arg::Report) {
        if let Err(error) = std::fs::write(file, p.text()) {
            eprintln!("{}", redact(&format!("The report is not written to {file}: {error}")));
            return Ok(1);
        }
        console::println(&format!("The report is written to {file}"));
    }
    Ok(worst.exit_code())
}

/// The name of a symbol for the verdict: [`verdict::WILDCARD`] for the wildcard.
fn symbol_name(symbol: &Symbol) -> String {
    match symbol {
        Symbol::Wildcard => verdict::WILDCARD.to_owned(),
        symbol => symbol.to_string(),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Prints the lines of the report with the secrets masked and keeps them for the report file. The listeners print
/// from the threads of the SDK.
#[derive(Default)]
struct Printer {
    report: Mutex<String>,
}

impl Printer {
    fn line(&self, text: impl AsRef<str>) {
        let line = redact(text.as_ref());
        let mut report = lock(&self.report);
        console::println(&line);
        report.push_str(&line);
        report.push('\n');
    }

    fn text(&self) -> String {
        lock(&self.report).clone()
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// A time of the report: the local time with milliseconds, `yyyyMMdd-HHmmss.SSS`.
fn time_text(millis: i64) -> String {
    TimeFormat::DEFAULT
        .with_millis()
        .format(millis)
        .unwrap_or_else(|_| millis.to_string())
}

/// The text of a connection error: `connect to <address> failed (<category>): <message>`, or `connection to ...
/// dropped` for a dropped connection.
fn connection_error_text(error: &ConnectionError) -> String {
    let what = if error.dropped {
        format!("connection to {} dropped", error.address)
    } else {
        format!("connect to {} failed", error.address)
    };
    match &error.message {
        Some(message) => format!("{what} ({}): {message}", error.category),
        None => format!("{what} ({})", error.category),
    }
}

/// The text of a connector: its name, address, kind and state, the addresses it is connected to, its connections and
/// the bytes read and written.
fn connector_text(connector: &MessageConnector) -> dxfeed_graal::Result<String> {
    let mut text = format!(
        "{} {}, {}, {}",
        connector.get_name()?,
        connector.get_address()?,
        connector.get_kind()?,
        connector.get_state()?
    );
    let current = connector.get_current_addresses()?;
    if !current.is_empty() {
        text.push_str(&format!(", connected to {}", current.join(",")));
    }
    let statistics = connector.get_statistics()?;
    text.push_str(&format!(
        ", {} connections ({} closed), read {} bytes, written {} bytes",
        connector.get_connection_count()?,
        connector.get_closed_connection_count()?,
        statistics.read_bytes,
        statistics.written_bytes
    ));
    Ok(text)
}

/// The time of an event for the lag: its event time, else the time of a quote, a trade or a time-series event; `0`
/// when it has none.
fn event_time(event: &EventRef<'_>) -> i64 {
    if let Some(time) = event.event_time().filter(|&time| time != 0) {
        return time;
    }
    event
        .downcast::<Quote>()
        .map(|e| e.time())
        .or_else(|| event.downcast::<Trade>().map(|e| e.time()))
        .or_else(|| event.downcast::<TradeETH>().map(|e| e.time()))
        .or_else(|| event.downcast::<NuamTrade>().map(|e| e.time()))
        .or_else(|| event.time())
        .unwrap_or(0)
}

/// The statistics of the events of a type.
#[derive(Default)]
struct TypeStats {
    count: u64,
    /// The time from the connect to the first events.
    first_after: Option<Duration>,
    first: Vec<String>,
    /// The number of the events with each of [`FLAGS`].
    flags: [u64; 4],
    lag_min: i64,
    lag_max: i64,
    lag_sum: i64,
    lag_count: i64,
    /// The number of the events and the receive time of the last one, per symbol.
    by_symbol: BTreeMap<String, (u64, i64)>,
}

/// What the listeners of the events of an address collect.
#[derive(Default)]
struct Collected {
    connect_time: Option<Instant>,
    types: BTreeMap<String, TypeStats>,
}

impl Collected {
    fn add<'a>(&mut self, name: &str, events: impl Iterator<Item = EventRef<'a>>) {
        let receive = now_millis();
        let connect_time = self.connect_time;
        let stats = self.types.entry(name.to_owned()).or_default();
        let mut any = false;
        for event in events {
            any = true;
            stats.count += 1;
            if stats.first.len() < FIRST_EVENTS {
                stats.first.push(event.to_string());
            }
            if let Some(flags) = event.event_flags() {
                for (i, (flag, _)) in FLAGS.iter().enumerate() {
                    if flags.contains(*flag) {
                        stats.flags[i] += 1;
                    }
                }
            }
            let time = event_time(&event);
            if time > 0 {
                let lag = receive - time;
                if stats.lag_count == 0 || lag < stats.lag_min {
                    stats.lag_min = lag;
                }
                if stats.lag_count == 0 || lag > stats.lag_max {
                    stats.lag_max = lag;
                }
                stats.lag_sum += lag;
                stats.lag_count += 1;
            }
            let symbol = event.symbol().map_or_else(|| "?".to_owned(), |s| s.into_owned());
            let entry = stats.by_symbol.entry(symbol).or_default();
            entry.0 += 1;
            entry.1 = receive;
        }
        if any && stats.first_after.is_none() {
            stats.first_after = Some(connect_time.map_or(Duration::ZERO, |t| t.elapsed()));
        }
    }
}

/// What the diagnosis of an address found.
struct AddressResult {
    address: String,
    verdict: Verdict,
    was_connected: bool,
    total: u64,
    counts: BTreeMap<String, u64>,
    received: BTreeSet<Pair>,
}

struct Diagnosis {
    printer: Arc<Printer>,
    duration: Duration,
    properties: Vec<(String, String)>,
    event_types: Vec<dxfeed_graal::EventType>,
    /// The names of the event types, sorted.
    types: Vec<String>,
    symbols: Vec<Symbol>,
    symbol_names: Vec<String>,
}

impl Diagnosis {
    fn address(&self, address: &str) -> Result<AddressResult, Box<dyn Error>> {
        let p = &self.printer;
        p.line("");
        p.line(format!("=== Address: {address}"));
        let (no_host_resolved, any_tcp_connected) = self.probe(address);

        p.line("Endpoint:");
        let endpoint = DXEndpoint::new_builder()
            .with_role(Role::Feed)
            .with_properties(self.properties.iter().map(|(key, value)| (key, value)))
            .with_name("DiagnoseTool")
            .build()?;
        let connected = Arc::new(AtomicBool::new(false));
        {
            let (printer, connected) = (Arc::clone(p), Arc::clone(&connected));
            endpoint.add_state_listener(move |old, new| {
                if new == State::Connected {
                    connected.store(true, Ordering::SeqCst);
                }
                printer.line(format!("  {} {old} -> {new}", time_text(now_millis())));
            })?;
        }
        let printer = Arc::clone(p);
        let mut counts: HashMap<String, i64> = HashMap::new();
        let listener = endpoint.add_message_connector_listener(move |connector| {
            let Ok(Some(error)) = connector.get_last_error() else {
                return;
            };
            let key = format!(
                "{} {}",
                connector.get_name().unwrap_or_default(),
                connector.get_address().unwrap_or_default()
            );
            let seen = counts.entry(key).or_default();
            if error.count > *seen {
                *seen = error.count;
                printer.line(format!(
                    "  {} connection error: {}",
                    time_text(now_millis()),
                    connection_error_text(&error)
                ));
            }
        });
        if let Err(error) = listener {
            p.line(format!("  the connection errors are not printed: {error}"));
        }

        let collected = Arc::new(Mutex::new(Collected::default()));
        let mut subscriptions: Vec<DXFeedSubscription<Event>> = Vec::new();
        for (event_type, name) in self.event_types.iter().zip(&self.types) {
            let subscription = endpoint.get_feed().create_subscription_with_types(&[*event_type])?;
            let (collected, name) = (Arc::clone(&collected), name.clone());
            subscription.add_event_listener(move |events| lock(&collected).add(&name, events))?;
            subscription.add_symbols(self.symbols.iter().cloned())?;
            subscriptions.push(subscription);
        }

        lock(&collected).connect_time = Some(Instant::now());
        let not_accepted = match endpoint.connect(address) {
            Ok(_) => {
                std::thread::sleep(self.duration);
                None
            }
            Err(error) => {
                p.line(format!("  the address is not accepted: {error}"));
                Some(error.to_string())
            }
        };

        match endpoint.get_connectors() {
            Ok(connectors) => {
                for connector in connectors {
                    match connector_text(&connector) {
                        Ok(text) => p.line(format!("  connector: {text}")),
                        Err(error) => p.line(format!("  the connector is not available: {error}")),
                    }
                }
            }
            Err(error) => p.line(format!("  the connectors are not available: {error}")),
        }
        let last_error = match endpoint.get_last_connection_error() {
            Ok(error) => error,
            Err(error) => {
                p.line(format!("  the last connection error is not available: {error}"));
                None
            }
        };
        if let Err(error) = endpoint.close_and_await_termination() {
            p.line(format!("  close failed: {error}"));
        }
        drop(subscriptions);

        let mut result = AddressResult {
            address: address.to_owned(),
            verdict: verdict::compute(&verdict::Input::default()),
            was_connected: connected.load(Ordering::SeqCst),
            total: 0,
            counts: BTreeMap::new(),
            received: BTreeSet::new(),
        };
        self.events(&lock(&collected), &mut result);
        result.verdict = verdict::compute(&verdict::Input {
            types: &self.types,
            symbols: &self.symbol_names,
            received: Some(&result.received),
            was_connected: result.was_connected,
            last_error: last_error.as_ref().map(|error| LastError {
                text: connection_error_text(error),
                is_dns: error.category == ConnectionErrorCategory::Dns,
            }),
            no_host_resolved,
        });
        if let Some(error) = not_accepted
            && result.verdict.kind == Kind::CannotConnect
        {
            result.verdict.hint = format!("The endpoint did not accept the address: {error}");
        }
        p.line(format!("Verdict: {}", result.verdict.kind));
        if !result.verdict.hint.is_empty() {
            p.line(format!("Hint: {}", result.verdict.hint));
        }
        for missing in &result.verdict.missing {
            p.line(format!("  no events: {missing}"));
        }
        if any_tcp_connected && !result.was_connected {
            p.line("Note: the TCP probe connected but the endpoint did not: often TLS, a login or a proxy.");
        }
        Ok(result)
    }

    /// Prints the network probe of the address; returns whether there were hosts and none of them resolved, and
    /// whether a TCP connect succeeded.
    fn probe(&self, address: &str) -> (bool, bool) {
        let p = &self.printer;
        p.line(format!(
            "Network probe (DNS, then a TCP connect to each IP address, {} ms each):",
            probe::PROBE_TIMEOUT.as_millis()
        ));
        let (mut any_host, mut any_resolved, mut any_connected) = (false, false, false);
        for target in address::split_address(address) {
            let (host, port) = match target.socket {
                Ok(socket) => socket,
                Err(reason) => {
                    p.line(format!("  {}: skipped, {reason}", target.part));
                    continue;
                }
            };
            any_host = true;
            let name = format!("{host}:{port}");
            match probe::probe_host(&host, port, probe::PROBE_TIMEOUT) {
                Err(error) => p.line(format!("  {name}: DNS failed: {error}")),
                Ok(probe) => {
                    any_resolved = true;
                    p.line(format!("  {name}: resolved to {} IP address(es)", probe.resolved));
                    for ip in probe.ips {
                        let ms = ip.elapsed.as_millis();
                        match ip.error {
                            None => {
                                any_connected = true;
                                p.line(format!("    {}: TCP connected in {ms} ms", ip.ip));
                            }
                            Some(error) => p.line(format!("    {}: TCP failed after {ms} ms: {error}", ip.ip)),
                        }
                    }
                }
            }
        }
        if !any_host {
            p.line("  (no host:port part to probe)");
        }
        (any_host && !any_resolved, any_connected)
    }

    /// Prints the events of each type and the last event per symbol, and fills the counts of the result.
    fn events(&self, collected: &Collected, result: &mut AddressResult) {
        let p = &self.printer;
        p.line("Events:");
        let none = TypeStats::default();
        for name in &self.types {
            let s = collected.types.get(name).unwrap_or(&none);
            if s.count == 0 {
                p.line(format!("  {name}: no events"));
                continue;
            }
            result.total += s.count;
            result.counts.insert(name.clone(), s.count);
            let after = s.first_after.unwrap_or_default().as_millis();
            p.line(format!(
                "  {name}: {} events, the first one {after} ms after the connect",
                s.count
            ));
            for text in &s.first {
                p.line(format!("    {text}"));
            }
            if s.flags.iter().sum::<u64>() > 0 {
                let flags: Vec<String> = FLAGS
                    .iter()
                    .zip(s.flags)
                    .map(|((_, flag), count)| format!("{flag} {count}"))
                    .collect();
                p.line(format!("    flags: {}", flags.join(", ")));
            }
            if s.lag_count == 0 {
                p.line("    receive time - event time: n/a (the events have no time)");
            } else {
                p.line(format!(
                    "    receive time - event time: min {} ms, avg {} ms, max {} ms",
                    s.lag_min,
                    s.lag_sum / s.lag_count,
                    s.lag_max
                ));
            }
        }
        let mut lines = Vec::new();
        for name in &self.types {
            let Some(s) = collected.types.get(name) else {
                continue;
            };
            for (symbol, (count, last)) in &s.by_symbol {
                result.received.insert((name.clone(), symbol.clone()));
                lines.push(format!("  {name} {symbol}: {} ({count} events)", time_text(*last)));
            }
        }
        if !lines.is_empty() {
            p.line("Last event per symbol:");
            for line in lines {
                p.line(line);
            }
        }
    }

    /// Prints the comparison of the results of two addresses.
    fn comparison(&self, first: &AddressResult, second: &AddressResult) {
        let p = &self.printer;
        p.line("");
        p.line("=== Comparison");
        for result in [first, second] {
            let connected = if result.was_connected {
                "connected"
            } else {
                "not connected"
            };
            p.line(format!(
                "  {}: {}, {} events, {connected}",
                result.address, result.verdict.kind, result.total
            ));
        }
        let names: BTreeSet<&String> = first.counts.keys().chain(second.counts.keys()).collect();
        for name in names {
            let count = |result: &AddressResult| result.counts.get(name).copied().unwrap_or(0);
            p.line(format!("  {name}: {} vs {}", count(first), count(second)));
        }
        for (this, other) in [(first, second), (second, first)] {
            let only: Vec<&Pair> = this.received.difference(&other.received).collect();
            for (t, s) in only.iter().take(ONLY_FROM_LIMIT) {
                p.line(format!("  only from {}: {t} {s}", this.address));
            }
            if only.len() > ONLY_FROM_LIMIT {
                p.line(format!(
                    "  only from {}: {} more",
                    this.address,
                    only.len() - ONLY_FROM_LIMIT
                ));
            }
        }
        if first.verdict.kind == second.verdict.kind {
            p.line("  The verdicts are the same.");
        } else {
            p.line("  The verdicts differ.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration(None), Ok(10));
        assert_eq!(duration(Some("1")), Ok(1));
        assert_eq!(duration(Some("3600")), Ok(3600));
        for value in ["x", "0", "-2", "3601", "1.5", ""] {
            assert_eq!(
                duration(Some(value)),
                Err(format!(
                    "The duration must be a whole number of seconds from 1 to 3600: {value}"
                ))
            );
        }
    }
}
