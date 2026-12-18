//! Shows the price levels of a symbol in a window: the orders of a market-by-order source (NTV by default) summed up by
//! price, by the `PriceLevelBook` of the console `PriceLevelBookSample`. The data feed is `DXFeed::get_instance`,
//! configured by the `dxfeed.system.properties` file of the current directory. Type a symbol or a source and press
//! Enter; the depth and the aggregation period change the running book.
//!
//! Usage, from the directory of the sample: `cargo run -p dxfeed-graal-samples --features gui --bin
//! DXFeedPriceLevelBookSample -- [<symbol> [<source>]]`; the levels of the symbol (AAPL by default) are shown at once.
//! It needs a display with OpenGL.

#[path = "../common/book_rows.rs"]
mod book_rows;
#[path = "../common/fonts.rs"]
mod fonts;
#[path = "../../Model/PriceLevelBookSample/price_level.rs"]
mod price_level;
#[path = "../../Model/PriceLevelBookSample/price_level_book.rs"]
mod price_level_book;

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use book_rows::{LevelRow, format_price, format_size};
use dxfeed_graal::event::OrderSource;
use dxfeed_graal::{DXEndpoint, DXFeed, ListenerId};
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use price_level::PriceLevel;
use price_level_book::PriceLevelBook;

const DEFAULT_SYMBOL: &str = "AAPL";
const DEFAULT_SOURCE: &str = "NTV";
const DEFAULT_DEPTH: usize = 10;
const MAX_DEPTH: usize = 100;
const DEFAULT_AGGREGATION_MS: u64 = 500;
const MAX_AGGREGATION_MS: u64 = 60_000;

/// What the listeners hand to the UI thread.
enum Update {
    /// The levels of the book of the generation `generation`, the best price first.
    Levels {
        generation: u64,
        bids: Vec<LevelRow>,
        asks: Vec<LevelRow>,
    },
    /// The state of the connection of the endpoint.
    Connection(String),
}

fn rows(levels: &[PriceLevel]) -> Vec<LevelRow> {
    levels
        .iter()
        .map(|level| LevelRow {
            price: level.get_price(),
            size: level.get_size(),
        })
        .collect()
}

/// The window. The book calls its listener on a thread of its own; the levels come to the UI thread through a channel
/// with the generation of the book, so that the levels of a closed book are dropped.
struct PriceLevelBookApp {
    endpoint: &'static DXEndpoint,
    feed: &'static DXFeed,
    state_listener: ListenerId,
    book: Option<PriceLevelBook>,
    sender: Sender<Update>,
    receiver: Receiver<Update>,
    context: egui::Context,
    /// The texts of the fields, applied on Enter or when a field loses the focus.
    symbol_text: String,
    source_text: String,
    symbol: String,
    source: String,
    depth: usize,
    aggregation_ms: u64,
    /// Changes with each book: the UI thread drops the levels of the previous books.
    generation: u64,
    connection: String,
    bids: Vec<LevelRow>,
    asks: Vec<LevelRow>,
    error: Option<String>,
}

impl PriceLevelBookApp {
    fn new(context: egui::Context, symbol: String, source: String) -> dxfeed_graal::Result<Self> {
        let endpoint = DXEndpoint::get_instance()?;
        let (sender, receiver) = mpsc::channel();
        let (state_sender, state_context) = (sender.clone(), context.clone());
        let state_listener = endpoint.add_state_listener(move |_old, new| {
            if state_sender.send(Update::Connection(new.to_string())).is_ok() {
                state_context.request_repaint();
            }
        })?;
        // The current state is read after the listener is added: a change between the two calls is not lost.
        let connection = endpoint.get_state()?.to_string();
        let mut app = PriceLevelBookApp {
            endpoint,
            feed: DXFeed::get_instance()?,
            state_listener,
            book: None,
            sender,
            receiver,
            context,
            symbol_text: symbol,
            source_text: source,
            symbol: String::new(),
            source: String::new(),
            depth: DEFAULT_DEPTH,
            aggregation_ms: DEFAULT_AGGREGATION_MS,
            generation: 0,
            connection,
            bids: Vec::new(),
            asks: Vec::new(),
            error: None,
        };
        app.subscribe();
        Ok(app)
    }

    /// Replaces the book with one for the symbol and the source of the fields. An empty symbol clears the tables and
    /// leaves no book; a source that cannot be used leaves no book and shows the reason.
    fn subscribe(&mut self) {
        let (symbol, source) = (self.symbol_text.trim().to_owned(), self.source_text.trim().to_owned());
        if symbol == self.symbol && source == self.source && self.book.is_some() {
            return;
        }
        // Dropping the book closes it; it waits for a running call of its listener, which takes no lock of the UI.
        self.book = None;
        (self.symbol, self.source) = (symbol, source);
        self.generation += 1;
        self.error = None;
        self.bids.clear();
        self.asks.clear();
        if self.symbol.is_empty() {
            return;
        }
        let book = OrderSource::value_of(&self.source).and_then(|source| {
            let (sender, context, generation) = (self.sender.clone(), self.context.clone(), self.generation);
            PriceLevelBook::new_builder()
                .with_feed(self.feed)
                .with_symbol(self.symbol.as_str())
                .with_source(source)
                .with_depth_limit(self.depth)
                .with_aggregation_period(Duration::from_millis(self.aggregation_ms))
                .with_listener(move |buy: &[PriceLevel], sell: &[PriceLevel]| {
                    let update = Update::Levels {
                        generation,
                        bids: rows(buy),
                        asks: rows(sell),
                    };
                    if sender.send(update).is_ok() {
                        context.request_repaint();
                    }
                })
                .build()
        });
        match book {
            Ok(book) => self.book = Some(book),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    /// Applies what the listeners sent since the last frame.
    fn receive(&mut self) {
        while let Ok(update) = self.receiver.try_recv() {
            match update {
                Update::Levels { generation, bids, asks } if generation == self.generation => {
                    (self.bids, self.asks) = (bids, asks)
                }
                Update::Levels { .. } => {}
                Update::Connection(state) => self.connection = state,
            }
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Symbol:");
            // Enter takes the focus away from a field too.
            let mut apply = ui
                .add(egui::TextEdit::singleline(&mut self.symbol_text).desired_width(140.0))
                .lost_focus();
            ui.label("Source:");
            apply |= ui
                .add(egui::TextEdit::singleline(&mut self.source_text).desired_width(80.0))
                .lost_focus();
            if apply {
                self.subscribe();
            }
            ui.label("Depth:");
            // The depth 0 shows all the levels.
            if ui
                .add(egui::DragValue::new(&mut self.depth).range(0..=MAX_DEPTH))
                .changed()
                && let Some(book) = &self.book
            {
                book.set_depth_limit(self.depth);
            }
            ui.label("Aggregation, ms:");
            let aggregation = egui::DragValue::new(&mut self.aggregation_ms)
                .range(0..=MAX_AGGREGATION_MS)
                .speed(10);
            if ui.add(aggregation).changed()
                && let Some(book) = &self.book
            {
                book.set_aggregation_period(Duration::from_millis(self.aggregation_ms));
            }
        });
        ui.weak(format!("Connection: {}", self.connection));
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        } else if self.symbol.is_empty() {
            ui.weak("Enter a symbol (for example AAPL) and press Enter.");
        } else if self.bids.is_empty() && self.asks.is_empty() {
            ui.weak(format!(
                "Waiting for the orders of {} from the source {}...",
                self.symbol, self.source
            ));
        }
    }
}

/// The levels of a side as a table, the best price first.
fn levels(ui: &mut egui::Ui, id: &str, title: &str, rows: &[LevelRow], price_color: egui::Color32) {
    ui.push_id(id, |ui| {
        ui.strong(title);
        let height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
        let right = egui::Layout::right_to_left(egui::Align::Center);
        TableBuilder::new(ui)
            .striped(true)
            .columns(Column::remainder(), 2)
            .cell_layout(right)
            .header(height, |mut header| {
                for title in ["Price", "Size"] {
                    header.col(|ui| {
                        ui.strong(title);
                    });
                }
            })
            .body(|body| {
                body.rows(height, rows.len(), |mut row| {
                    let level = rows[row.index()];
                    row.col(|ui| {
                        ui.colored_label(price_color, format_price(level.price));
                    });
                    row.col(|ui| {
                        ui.label(format_size(level.size));
                    });
                });
            });
    });
}

impl eframe::App for PriceLevelBookApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive();
        egui::TopBottomPanel::top("controls").show(context, |ui| self.controls(ui));
        egui::CentralPanel::default().show(context, |ui| {
            let (bid, ask) = if ui.visuals().dark_mode {
                (egui::Color32::LIGHT_GREEN, egui::Color32::LIGHT_RED)
            } else {
                (egui::Color32::DARK_GREEN, egui::Color32::DARK_RED)
            };
            ui.columns(2, |columns| {
                levels(&mut columns[0], "bid", "BID", &self.bids, bid);
                levels(&mut columns[1], "ask", "ASK", &self.asks, ask);
            });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.book = None;
        if let Err(error) = self.endpoint.remove_state_listener(self.state_listener) {
            eprintln!("{error}");
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let symbol = args.next().unwrap_or_else(|| DEFAULT_SYMBOL.to_owned());
    let source = args.next().unwrap_or_else(|| DEFAULT_SOURCE.to_owned());
    let fonts = fonts::system_fonts()?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DXFeed Price Level Book")
            .with_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "DXFeedPriceLevelBookSample",
        options,
        Box::new(|creation| {
            creation.egui_ctx.set_fonts(fonts);
            Ok(Box::new(PriceLevelBookApp::new(
                creation.egui_ctx.clone(),
                symbol,
                source,
            )?))
        }),
    )?;
    Ok(())
}
