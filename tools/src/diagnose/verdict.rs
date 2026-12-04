//! The verdict of a diagnosis and the exit status of the tool.

use std::collections::BTreeSet;
use std::fmt;

/// The kind of a verdict, from the best to the worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Data,
    PartialData,
    ConnectedNoData,
    CannotConnect,
    CannotResolve,
}

impl Kind {
    /// The exit status of the tool: 0 for data, 2 to 5 for the others; 1 is left for an error.
    pub fn exit_code(self) -> u8 {
        match self {
            Kind::Data => 0,
            Kind::PartialData => 2,
            Kind::ConnectedNoData => 3,
            Kind::CannotConnect => 4,
            Kind::CannotResolve => 5,
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Data => "DATA",
            Kind::PartialData => "PARTIAL DATA",
            Kind::ConnectedNoData => "CONNECTED, NO DATA",
            Kind::CannotConnect => "CANNOT CONNECT",
            Kind::CannotResolve => "CANNOT RESOLVE",
        })
    }
}

/// The symbol that stands for every symbol.
pub const WILDCARD: &str = "*";

/// An event type and a symbol, by their names.
pub type Pair = (String, String);

/// The last connection error of the endpoint, for a verdict.
#[derive(Debug, Clone)]
pub struct LastError {
    pub text: String,
    /// Whether the host name of the address did not resolve.
    pub is_dns: bool,
}

/// What a verdict is computed from.
#[derive(Debug, Default)]
pub struct Input<'a> {
    /// The requested types and symbols; the symbol [`WILDCARD`] matches any symbol.
    pub types: &'a [String],
    pub symbols: &'a [String],
    /// The type and symbol pairs of the received events.
    pub received: Option<&'a BTreeSet<Pair>>,
    /// Whether the endpoint was connected at some time.
    pub was_connected: bool,
    pub last_error: Option<LastError>,
    /// Whether the probe had hosts and none of them resolved.
    pub no_host_resolved: bool,
}

/// The result of a diagnosis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub kind: Kind,
    pub hint: String,
    /// The requested type and symbol pairs without events, as `<type> <symbol>`; only for [`Kind::PartialData`].
    pub missing: Vec<String>,
}

pub const HINT_PARTIAL: &str = "No events for some symbols: check the spelling of the symbols and the entitlements for \
                                them; a symbol that does not trade now is silent too.";
pub const HINT_NO_DATA: &str = "The endpoint connected but no events came: likely not entitled or not in the endpoint \
                                filter; check the endpoint IPF. A symbol that does not trade now is silent too.";
pub const HINT_RESOLVE: &str = "The host name does not resolve: check the address and the DNS of this machine.";
pub const HINT_NO_ERROR: &str = "The endpoint did not connect and reported no connection error.";
const LAST_ERROR: &str = "Last connection error: ";

/// Computes the verdict of a diagnosis.
pub fn compute(input: &Input<'_>) -> Verdict {
    let mut present = 0;
    let mut missing = Vec::new();
    for event_type in input.types {
        for symbol in input.symbols {
            if has_data(input.received, event_type, symbol) {
                present += 1;
            } else {
                missing.push(format!("{event_type} {symbol}"));
            }
        }
    }
    let verdict = |kind, hint: String| Verdict {
        kind,
        hint,
        missing: Vec::new(),
    };
    match &input.last_error {
        _ if present > 0 && missing.is_empty() => verdict(Kind::Data, String::new()),
        _ if present > 0 => Verdict {
            kind: Kind::PartialData,
            hint: HINT_PARTIAL.to_owned(),
            missing,
        },
        None if input.was_connected => verdict(Kind::ConnectedNoData, HINT_NO_DATA.to_owned()),
        Some(error) if input.was_connected => verdict(
            Kind::ConnectedNoData,
            format!("{HINT_NO_DATA} {LAST_ERROR}{}", error.text),
        ),
        Some(error) if error.is_dns => verdict(
            Kind::CannotResolve,
            format!("{HINT_RESOLVE} Last error: {}", error.text),
        ),
        None if input.no_host_resolved => verdict(Kind::CannotResolve, HINT_RESOLVE.to_owned()),
        Some(error) => verdict(Kind::CannotConnect, format!("{LAST_ERROR}{}", error.text)),
        None => verdict(Kind::CannotConnect, HINT_NO_ERROR.to_owned()),
    }
}

fn has_data(received: Option<&BTreeSet<Pair>>, event_type: &str, symbol: &str) -> bool {
    let Some(received) = received else {
        return false;
    };
    if symbol == WILDCARD {
        received.iter().any(|(t, _)| t == event_type)
    } else {
        received.contains(&(event_type.to_owned(), symbol.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    fn pairs(items: &[(&str, &str)]) -> BTreeSet<Pair> {
        items.iter().map(|(t, s)| ((*t).to_owned(), (*s).to_owned())).collect()
    }

    fn error(text: &str, is_dns: bool) -> Option<LastError> {
        Some(LastError {
            text: text.to_owned(),
            is_dns,
        })
    }

    #[test]
    fn data_and_partial_data() {
        let (types, symbols) = (strings(&["Quote", "Trade"]), strings(&["AAPL", "IBM"]));
        let all = pairs(&[("Quote", "AAPL"), ("Quote", "IBM"), ("Trade", "AAPL"), ("Trade", "IBM")]);
        let input = |received| Input {
            types: &types,
            symbols: &symbols,
            received: Some(received),
            ..Input::default()
        };
        let data = compute(&input(&all));
        assert_eq!(
            (data.kind, data.hint.as_str(), data.kind.exit_code()),
            (Kind::Data, "", 0)
        );
        let partial = compute(&input(&pairs(&[("Quote", "AAPL")])));
        assert_eq!(partial.kind, Kind::PartialData);
        assert_eq!(partial.hint, HINT_PARTIAL);
        assert_eq!(partial.missing, ["Quote IBM", "Trade AAPL", "Trade IBM"]);
        assert_eq!(partial.kind.exit_code(), 2);
    }

    #[test]
    fn the_wildcard_matches_any_symbol() {
        let (types, symbols) = (strings(&["Quote"]), strings(&[WILDCARD]));
        let received = pairs(&[("Quote", "MSFT")]);
        let input = Input {
            types: &types,
            symbols: &symbols,
            received: Some(&received),
            ..Input::default()
        };
        assert_eq!(compute(&input).kind, Kind::Data);
    }

    #[test]
    fn no_data() {
        let (types, symbols) = (strings(&["Quote"]), strings(&["AAPL"]));
        let base = || Input {
            types: &types,
            symbols: &symbols,
            ..Input::default()
        };
        let connected = compute(&Input {
            was_connected: true,
            ..base()
        });
        assert_eq!(
            (connected.kind, connected.hint.as_str()),
            (Kind::ConnectedNoData, HINT_NO_DATA)
        );
        assert!(connected.missing.is_empty());
        assert_eq!(connected.kind.exit_code(), 3);
        let with_error = compute(&Input {
            was_connected: true,
            last_error: error("closed", false),
            ..base()
        });
        assert_eq!(with_error.hint, format!("{HINT_NO_DATA} Last connection error: closed"));

        let dns = compute(&Input {
            last_error: error("unknown host", true),
            ..base()
        });
        assert_eq!((dns.kind, dns.kind.exit_code()), (Kind::CannotResolve, 5));
        assert_eq!(dns.hint, format!("{HINT_RESOLVE} Last error: unknown host"));
        let unresolved = compute(&Input {
            no_host_resolved: true,
            ..base()
        });
        assert_eq!(
            (unresolved.kind, unresolved.hint.as_str()),
            (Kind::CannotResolve, HINT_RESOLVE)
        );
        // Only a DNS error or no error at all makes CANNOT RESOLVE.
        let refused = compute(&Input {
            last_error: error("refused", false),
            no_host_resolved: true,
            ..base()
        });
        assert_eq!((refused.kind, refused.kind.exit_code()), (Kind::CannotConnect, 4));
        assert_eq!(refused.hint, "Last connection error: refused");
        let nothing = compute(&base());
        assert_eq!(
            (nothing.kind, nothing.hint.as_str()),
            (Kind::CannotConnect, HINT_NO_ERROR)
        );
    }

    #[test]
    fn names_and_order() {
        assert_eq!(Kind::ConnectedNoData.to_string(), "CONNECTED, NO DATA");
        assert!(Kind::Data < Kind::PartialData && Kind::CannotConnect < Kind::CannotResolve);
    }
}
