//! Shows the last trades of a symbol (`TimeAndSale` events) and the description of the instrument (`Profile`) in the
//! terminal, the terminal variant of `DXFeedTimeAndSalesSample`. The data feed is `DXFeed::get_instance`, configured by
//! the `dxfeed.system.properties` file of the current directory. Press q or Esc to quit.
//!
//! A regional symbol such as `AAPL&Q` is used as it is for the trades, and its base symbol `AAPL` for the profile:
//! profiles are published for composite symbols only.
//!
//! Usage, from the directory of the sample: `cargo run -p dxfeed-graal-samples --features tui --bin
//! TimeAndSalesConsoleSample -- <symbol>`.

// The sample shows one symbol, so it never clears the store.
#[allow(dead_code)]
#[path = "../../UI/common/time_and_sales_store.rs"]
mod time_and_sales_store;
mod trades_view;

use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use dxfeed_graal::event::market_event_symbols::get_base_symbol;
use dxfeed_graal::event::{Profile, TimeAndSale};
use dxfeed_graal::model::IndexedTxModel;
use dxfeed_graal::{DXFeed, DXFeedSubscription, logging};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use time_and_sales_store::{TimeAndSaleRow, TimeAndSalesStore};
use trades_view::TradesView;

const NUMBER_OF_PRESENT_TRADES: usize = 30;

/// What the listeners hand to the main thread.
enum Update {
    Trades {
        rows: Vec<TimeAndSaleRow>,
        is_snapshot: bool,
    },
    Description(String),
    /// The first line of a message of the log of the SDK.
    Log(String),
}

fn print_usage() {
    println!(
        r#"
Usage:
TimeAndSalesConsoleSample <symbol>

Where:
    symbol - The symbol of the trades, for example AAPL or AAPL&Q.

The address is read from the dxfeed.system.properties file of the current directory.
Press q or Esc to quit."#
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [symbol] = args.as_slice() else {
        print_usage();
        return Ok(());
    };
    if matches!(symbol.as_str(), "-h" | "--help") {
        print_usage();
        return Ok(());
    }

    let (sender, receiver) = mpsc::channel();
    // The SDK logs to the console, which would overwrite the screen: the sample shows the last message instead.
    let log_sender = sender.clone();
    logging::set_handler(move |record| {
        let line = record.message.lines().next().unwrap_or_default();
        let _ = log_sender.send(Update::Log(line.to_owned()));
    })?;
    let feed = DXFeed::get_instance()?;

    let profiles = feed.create_subscription::<Profile>()?;
    let profile_sender = sender.clone();
    profiles.add_event_listener(move |profiles| {
        for profile in profiles {
            if let Some(description) = profile.description() {
                let _ = profile_sender.send(Update::Description(description.into_owned()));
            }
        }
    })?;
    profiles.set_symbols([get_base_symbol(symbol)])?;

    let model = IndexedTxModel::<TimeAndSale>::new_builder()
        .with_feed(feed)
        .with_symbol(symbol.as_str())
        .with_batch_processing(true)
        .with_snapshot_processing(true)
        .with_listener(move |_source, sales, is_snapshot| {
            let rows = sales.map(|sale| TimeAndSaleRow::from_event(&sale.to_owned())).collect();
            let _ = sender.send(Update::Trades { rows, is_snapshot });
        })
        .build()?;

    // Raw mode and the alternate screen; ratatui restores the terminal on a panic too.
    let mut terminal = ratatui::try_init()?;
    let result = run(&mut terminal, symbol, &receiver);
    ratatui::restore();

    // Dropping the model closes it; the subscription closes explicitly to report an error.
    drop(model);
    close(profiles);
    Ok(result?)
}

/// Draws the screen every 100 ms with what the listeners sent until q, Esc or Ctrl+C.
fn run(terminal: &mut DefaultTerminal, symbol: &str, receiver: &Receiver<Update>) -> std::io::Result<()> {
    let mut store = TimeAndSalesStore::new(NUMBER_OF_PRESENT_TRADES);
    let mut rows = Vec::new();
    let mut description = String::new();
    let mut log = String::new();
    loop {
        let mut changed = false;
        while let Ok(update) = receiver.try_recv() {
            match update {
                Update::Trades { rows, is_snapshot } => {
                    store.apply(rows, is_snapshot);
                    changed = true;
                }
                Update::Description(text) => description = text,
                Update::Log(line) => log = line,
            }
        }
        if changed {
            rows = store.rows();
        }
        terminal.draw(|frame| {
            let view = TradesView {
                symbol,
                description: &description,
                rows: &rows,
                log: &log,
            };
            frame.render_widget(view, frame.area());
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

fn close(profiles: DXFeedSubscription<Profile>) {
    if let Err(error) = profiles.close() {
        eprintln!("{error}");
    }
}
