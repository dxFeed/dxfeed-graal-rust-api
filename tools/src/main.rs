//! Tools: a collection of useful utilities that use the dxFeed API, as the Tools of the C++ and .NET APIs.
//!
//! `Tools <tool> [...]` runs a tool; `Tools Help <tool>` shows its arguments.

mod args;
mod articles;
mod connect;
mod console;
#[cfg(feature = "experimental")]
mod diagnose;
mod dump;
mod help;
mod latency_test;
mod metrics;
mod net_test;
mod perf_test;
#[cfg(test)]
#[path = "../../dxfeed-graal/tests/support/ports.rs"]
mod ports;
mod qds;
mod stats;
mod tape;

use std::error::Error;
use std::process::ExitCode;

use dxfeed_graal::system;

use crate::args::ParseResult;
use crate::help::Info;

/// A tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Connect,
    #[cfg(feature = "experimental")]
    Diagnose,
    Dump,
    Help,
    LatencyTest,
    NetTest,
    PerfTest,
    Qds,
}

impl Tool {
    /// Every tool.
    pub const ALL: &'static [Tool] = &[
        Tool::Connect,
        #[cfg(feature = "experimental")]
        Tool::Diagnose,
        Tool::Dump,
        Tool::Help,
        Tool::LatencyTest,
        Tool::NetTest,
        Tool::PerfTest,
        Tool::Qds,
    ];

    /// The tool with this name, in any case.
    pub fn find(name: &str) -> Option<Tool> {
        Tool::ALL
            .iter()
            .copied()
            .find(|tool| tool.info().name.eq_ignore_ascii_case(name))
    }

    /// The help screen contents of the tool.
    pub fn info(self) -> &'static Info {
        match self {
            Tool::Connect => &connect::INFO,
            #[cfg(feature = "experimental")]
            Tool::Diagnose => &diagnose::INFO,
            Tool::Dump => &dump::INFO,
            Tool::Help => &help::HELP,
            Tool::LatencyTest => &latency_test::INFO,
            Tool::NetTest => &net_test::INFO,
            Tool::PerfTest => &perf_test::INFO,
            Tool::Qds => &qds::INFO,
        }
    }

    /// Checks the parsed arguments beyond their positions and names, with a message for the help screen.
    fn check(self, args: &args::Parsed) -> Result<(), String> {
        match self {
            #[cfg(feature = "experimental")]
            Tool::Diagnose => diagnose::check(args),
            Tool::LatencyTest => latency_test::exchange_codes(args.get(args::Arg::IgnoreExchanges)).map(drop),
            _ => Ok(()),
        }
    }

    /// The exit code of an argument error: 1 for a tool whose exit code means something (as in the C++ Tools), 0 for
    /// the others.
    fn argument_error_code(self) -> u8 {
        match self {
            #[cfg(feature = "experimental")]
            Tool::Diagnose => 1,
            _ => 0,
        }
    }

    /// Runs the tool and returns its exit code.
    fn run(self, args: &args::Parsed) -> Result<u8, Box<dyn Error>> {
        match self {
            #[cfg(feature = "experimental")]
            Tool::Diagnose => return diagnose::run(args),
            Tool::Connect => connect::run(args)?,
            Tool::Dump => dump::run(args)?,
            Tool::Help => help::run(args),
            Tool::LatencyTest => latency_test::run(args)?,
            // NetTest parses its own command line and runs from main(), before the common properties.
            Tool::NetTest => unreachable!("NetTest runs before the argument parsing"),
            Tool::PerfTest => perf_test::run(args)?,
            Tool::Qds => qds::run(args)?,
        }
        Ok(0)
    }
}

/// Runs the tool that the arguments name and returns the exit code.
fn run(args: &[String]) -> Result<u8, Box<dyn Error>> {
    system::set_property("dxfeed.wildcard.enable", "true")?;
    // Enables the experimental dxLink connector and its scheme.
    system::set_property("dxfeed.experimental.dxlink.enable", "true")?;
    system::set_property("scheme", "ext:opt:sysprops,resource:dxlink.xml")?;

    let Some(first) = args.first().filter(|first| !matches!(first.as_str(), "-h" | "--help")) else {
        console::println(&help::tools_screen());
        return Ok(0);
    };
    if first == "--version" {
        console::println(&help::tools_name());
        return Ok(0);
    }
    let Some(tool) = Tool::find(first) else {
        console::println(&help::tools_screen());
        return Ok(0);
    };
    match args::parse(tool.info().args, &args[1..]) {
        ParseResult::Help => {
            console::println(&help::tools_name());
            console::println(&help::tool_screen(tool.info(), None));
        }
        ParseResult::Error(error) => {
            console::println(&help::tools_name());
            console::println(&help::tool_screen(tool.info(), Some(&error)));
            return Ok(tool.argument_error_code());
        }
        ParseResult::Ok(parsed) => match tool.check(&parsed) {
            Ok(()) => return tool.run(&parsed),
            Err(error) => {
                console::println(&help::tools_name());
                console::println(&help::tool_screen(tool.info(), Some(&error)));
                return Ok(tool.argument_error_code());
            }
        },
    }
    Ok(0)
}

fn main() -> ExitCode {
    // An argument that is not UTF-8 is taken with its invalid bytes replaced, as the C++ tools take any bytes.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    // NetTest passes its -X options to the isolate, so it goes before the common properties create the isolate.
    if args.first().and_then(|first| Tool::find(first)) == Some(Tool::NetTest) {
        return net_test::main(&args[1..]);
    }
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            // The error of the SDK may carry the address with its login, password or token.
            eprintln!("{}", dxfeed_graal::redact::redact(&error.to_string()));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn net_test_is_found_in_any_case() {
        assert_eq!(Tool::find("nettest"), Some(Tool::NetTest));
        assert_eq!(Tool::find("NetTest"), Some(Tool::NetTest));
    }
}
