//! Draws the candles of a candle symbol (`Candle` events) from a from-time as a candlestick chart in the terminal, the
//! terminal variant of `DXFeedCandleChartSample`. The data feed is `DXFeed::get_instance`, configured by the
//! `dxfeed.system.properties` file of the current directory. The chart shows the newest candles that fit the width.
//! Press q or Esc to quit.
//!
//! Usage, from the directory of the sample: `cargo run -p dxfeed-graal-samples --features tui --bin
//! CandleChartConsoleSample -- [<symbol> [<from-time>]]`.

// The sample shows one symbol, so it never clears the candles.
#[allow(dead_code)]
#[path = "../../UI/common/candle_list.rs"]
mod candle_list;
mod candle_widget;
#[path = "../../UI/common/dates.rs"]
mod dates;

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use candle_list::{CandleList, CandleRow};
use candle_widget::CandleChart;
use dxfeed_graal::event::{Candle, CandleSymbol};
use dxfeed_graal::model::TimeSeriesTxModel;
use dxfeed_graal::{DXFeed, TimeFormat, logging};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Stylize;
use ratatui::text::Line;

const DEFAULT_SYMBOL: &str = "AAPL{=d}";

/// What the listeners hand to the main thread.
enum Update {
    /// The candles of a transaction.
    Candles { rows: Vec<CandleRow>, is_snapshot: bool },
    /// The first line of a message of the log of the SDK.
    Log(String),
}

fn print_usage() {
    println!(
        r#"
Usage:
CandleChartConsoleSample [<symbol> [<from-time>]]

Where:
    symbol    - The candle symbol, {DEFAULT_SYMBOL} by default.
    from-time - The time of the first candle, for example 20260101; six months ago by default. An unparsable
                from-time means from the beginning.

The address is read from the dxfeed.system.properties file of the current directory.
Press q or Esc to quit."#
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() > 2 || args.iter().any(|arg| matches!(arg.as_str(), "-h" | "--help")) {
        print_usage();
        return Ok(());
    }
    let symbol = args.first().map_or(DEFAULT_SYMBOL, String::as_str);
    let from_time_text = args.get(1).cloned().unwrap_or_else(dates::six_months_ago);
    let from_time = dates::parse_from_time(&from_time_text);

    let (sender, receiver) = mpsc::channel();
    // The SDK logs to the console, which would overwrite the screen: the sample shows the last message instead.
    let log_sender = sender.clone();
    logging::set_handler(move |record| {
        let line = record.message.lines().next().unwrap_or_default();
        let _ = log_sender.send(Update::Log(line.to_owned()));
    })?;

    let model = TimeSeriesTxModel::<Candle>::new_builder()
        .with_feed(DXFeed::get_instance()?)
        .with_symbol(CandleSymbol::value_of(symbol)?)
        .with_from_time(from_time)
        .with_snapshot_processing(true)
        .with_listener(move |_source, candles, is_snapshot| {
            let rows = candles
                .map(|candle| CandleRow::from_event(&candle.to_owned()))
                .collect();
            let _ = sender.send(Update::Candles { rows, is_snapshot });
        })
        .build()?;

    // Raw mode and the alternate screen; ratatui restores the terminal on a panic too.
    let mut terminal = ratatui::try_init()?;
    let title = format!("{symbol} from {}", date(from_time));
    let result = run(&mut terminal, &title, &receiver);
    ratatui::restore();

    // Dropping the model closes it.
    drop(model);
    Ok(result?)
}

/// Draws the chart every 100 ms with what the listener sent until q, Esc or Ctrl+C.
fn run(terminal: &mut DefaultTerminal, title: &str, receiver: &Receiver<Update>) -> std::io::Result<()> {
    let mut candles = CandleList::default();
    let mut log = String::new();
    loop {
        while let Ok(update) = receiver.try_recv() {
            match update {
                Update::Candles { rows, is_snapshot } => candles.apply(rows, is_snapshot),
                Update::Log(line) => log = line,
            }
        }
        terminal.draw(|frame| {
            let [header, chart, footer] =
                Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)])
                    .areas(frame.area());
            let range = match (candles.candles().first(), candles.candles().last()) {
                (Some(first), Some(last)) => {
                    format!(
                        "{} candles, {} to {}",
                        candles.candles().len(),
                        date(first.time),
                        date(last.time)
                    )
                }
                _ => "no candles".to_owned(),
            };
            frame.render_widget(Line::from(vec![title.bold(), "  ".into(), range.into()]), header);
            frame.render_widget(
                CandleChart {
                    candles: candles.candles(),
                },
                chart,
            );
            frame.render_widget(Line::from(vec!["q or Esc: quit  ".dim(), log.as_str().dim()]), footer);
        })?;
        if event::poll(Duration::from_millis(100))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && (matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
                || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL)))
        {
            return Ok(());
        }
    }
}

/// The date of a time as `yyyy-MM-dd` in the default time zone; "the beginning" for 0.
fn date(time: i64) -> String {
    if time == 0 {
        return "the beginning".to_owned();
    }
    let Ok(text) = TimeFormat::DEFAULT.format(time) else {
        return time.to_string();
    };
    match (text.get(0..4), text.get(4..6), text.get(6..8)) {
        (Some(y), Some(m), Some(d)) => format!("{y}-{m}-{d}"),
        _ => text,
    }
}
