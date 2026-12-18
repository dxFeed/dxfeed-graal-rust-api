//! Shows the order book of a symbol that `OrderBookModel` builds (the bid and the ask sides) and the description of
//! the instrument (`Profile`) in a window. The data feed is `DXFeed::get_instance`, configured by the
//! `dxfeed.system.properties` file of the current directory. Type a symbol and press Enter; the filter and the lot size
//! change the book at once.
//!
//! A regional symbol such as `AAPL&Q` is used as it is for the book, and its base symbol `AAPL` for the profile:
//! profiles are published for composite symbols only.
//!
//! Usage, from the directory of the sample: `cargo run -p dxfeed-graal-samples --features gui --bin
//! DXFeedMarketDepthSample -- [<symbol>]`; the book of the symbol (AAPL by default) is shown at once. It needs a
//! display with OpenGL.

#[path = "../common/book_rows.rs"]
mod book_rows;
#[path = "../common/fonts.rs"]
mod fonts;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use book_rows::{OrderRow, format_exchange, format_price, format_size};
use dxfeed_graal::event::Profile;
use dxfeed_graal::event::market_event_symbols::get_base_symbol;
use dxfeed_graal::model::{OrderBookModel, OrderBookModelFilter};
use dxfeed_graal::{DXFeed, DXFeedSubscription, ManualExecutor, TimeFormat};
use eframe::egui;
use egui_extras::{Column, TableBuilder};

const DEFAULT_SYMBOL: &str = "AAPL";
/// The most orders of one side the window keeps: the filter ORDER of a liquid symbol has thousands of them.
const MAX_ROWS_PER_SIDE: usize = 1000;
/// How often the window runs the tasks of the model when nothing else repaints it.
const POLL_PERIOD: Duration = Duration::from_millis(100);

/// The description of the profile of a symbol, from the listener of the subscription.
struct Description {
    symbol: String,
    description: String,
}

/// The cells of an order as the table shows them.
struct Cells([String; 7]);

impl Cells {
    const HEADERS: [&'static str; 7] = ["EX", "MM", "Price", "Size", "Scope", "Source", "Time"];

    fn new(row: &OrderRow) -> Self {
        let time = if row.time > 0 {
            TimeFormat::DEFAULT
                .with_millis()
                .format(row.time)
                .unwrap_or_else(|_| row.time.to_string())
        } else {
            String::new()
        };
        Cells([
            format_exchange(row.exchange_code),
            row.market_maker.clone(),
            format_price(row.price),
            format_size(row.size),
            row.scope.clone(),
            row.source.clone(),
            time,
        ])
    }
}

/// The window. The model is not thread-safe: its tasks run on a manual executor of the UI thread, inside `update`, so
/// its listener, its setters and the reading of its lists all run on the UI thread. The profiles come from a thread
/// of the SDK through a channel.
struct MarketDepthApp {
    executor: ManualExecutor,
    model: OrderBookModel,
    /// Set by the listener of the model: the book changed since the window read it.
    book_changed: Arc<AtomicBool>,
    profiles: DXFeedSubscription<Profile>,
    descriptions: Receiver<Description>,
    bids: Vec<Cells>,
    asks: Vec<Cells>,
    /// The text of the symbol field, applied on Enter or when the field loses the focus.
    symbol_text: String,
    symbol: String,
    profile_symbol: String,
    description: String,
    filter: OrderBookModelFilter,
    lot_size: i32,
    error: Option<String>,
}

impl MarketDepthApp {
    fn new(context: egui::Context, symbol: String) -> dxfeed_graal::Result<Self> {
        let feed = DXFeed::get_instance()?;
        let (sender, descriptions) = mpsc::channel();
        let profiles = feed.create_subscription::<Profile>()?;
        profiles.add_event_listener(move |profiles| {
            for profile in profiles {
                let Some(description) = profile.description() else {
                    continue;
                };
                let description = Description {
                    symbol: profile.symbol().into_owned(),
                    description: description.into_owned(),
                };
                if sender.send(description).is_ok() {
                    context.request_repaint();
                }
            }
        })?;

        let executor = ManualExecutor::new()?;
        let model = OrderBookModel::new()?;
        model.set_executor(Some(&executor))?;
        let book_changed = Arc::new(AtomicBool::new(false));
        let changed = Arc::clone(&book_changed);
        // The listener only marks the book: the window copies it once per frame, however many changes came.
        model.add_listener(move || changed.store(true, Ordering::Relaxed))?;
        model.attach(feed)?;

        let mut app = MarketDepthApp {
            executor,
            model,
            book_changed,
            profiles,
            descriptions,
            bids: Vec::new(),
            asks: Vec::new(),
            symbol_text: symbol,
            symbol: String::new(),
            profile_symbol: String::new(),
            description: String::new(),
            filter: OrderBookModelFilter::All,
            lot_size: 1,
            error: None,
        };
        app.on_symbol_changed();
        Ok(app)
    }

    /// Switches the book to the symbol of the field; the filter and the lot size stay. An empty symbol clears the
    /// book.
    fn on_symbol_changed(&mut self) {
        let symbol = self.symbol_text.trim().to_owned();
        if symbol == self.symbol {
            return;
        }
        self.symbol = symbol;
        self.error = None;
        let result = self
            .model
            .set_symbol(Some(self.symbol.as_str()).filter(|symbol| !symbol.is_empty()));
        self.report(result);
        // The model keeps its orders (and does not call the listener) when the symbol is the same.
        self.book_changed.store(true, Ordering::Relaxed);

        // AAPL and AAPL&Q share the profile: the subscription would not deliver it again, so the description stays.
        let profile_symbol = get_base_symbol(&self.symbol).to_owned();
        if profile_symbol != self.profile_symbol {
            self.profile_symbol = profile_symbol;
            self.description.clear();
            let result = if self.profile_symbol.is_empty() {
                self.profiles.clear()
            } else {
                self.profiles.set_symbols([self.profile_symbol.as_str()])
            };
            self.report(result);
        }
    }

    fn report(&mut self, result: dxfeed_graal::Result<()>) {
        if let Err(error) = result {
            self.error = Some(error.to_string());
        }
    }

    /// Runs the tasks of the model, reads the book if it changed and takes the descriptions the listener sent.
    fn receive(&mut self) {
        let result = self.executor.process_all_pending();
        self.report(result);
        if self.book_changed.swap(false, Ordering::Relaxed) {
            let book = self.read_side(true).and_then(|bids| Ok((bids, self.read_side(false)?)));
            match book {
                Ok((bids, asks)) => (self.bids, self.asks) = (bids, asks),
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        while let Ok(Description { symbol, description }) = self.descriptions.try_recv() {
            if symbol == self.profile_symbol {
                self.description = description;
            }
        }
    }

    fn read_side(&self, buy: bool) -> dxfeed_graal::Result<Vec<Cells>> {
        let orders = if buy {
            self.model.get_buy_orders()?
        } else {
            self.model.get_sell_orders()?
        };
        let rows = OrderRow::from_orders(&orders.to_vec()?, MAX_ROWS_PER_SIDE);
        Ok(rows.iter().map(Cells::new).collect())
    }

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Symbol:");
            let field = egui::TextEdit::singleline(&mut self.symbol_text).desired_width(160.0);
            // Enter takes the focus away from the field too.
            if ui.add(field).lost_focus() {
                self.on_symbol_changed();
            }
            ui.label("Filter:");
            let mut filter = self.filter;
            egui::ComboBox::from_id_salt("filter")
                .selected_text(filter.get_name())
                .width(260.0)
                .show_ui(ui, |ui| {
                    for value in OrderBookModelFilter::ALL {
                        ui.selectable_value(&mut filter, value, value.get_name());
                    }
                });
            if filter != self.filter {
                self.filter = filter;
                let result = self.model.set_filter(filter);
                self.report(result);
            }
            ui.label("Lot size:");
            let mut lot_size = self.lot_size;
            ui.add(egui::DragValue::new(&mut lot_size).range(1..=1_000_000));
            if lot_size != self.lot_size {
                self.lot_size = lot_size;
                let result = self.model.set_lot_size(lot_size);
                self.report(result);
            }
        });
        ui.label(&self.description);
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        } else if self.symbol.is_empty() {
            ui.weak("Enter a symbol (for example AAPL) and press Enter.");
        } else if self.bids.is_empty() && self.asks.is_empty() {
            ui.weak(format!("Waiting for the orders of {}...", self.symbol));
        }
    }
}

/// A side of the book as a table; the top of the side (the best price) is the first row.
fn side(ui: &mut egui::Ui, id: &str, title: &str, rows: &[Cells]) {
    ui.push_id(id, |ui| {
        ui.strong(title);
        // The cells do not wrap: the columns take the width of their text.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
        TableBuilder::new(ui)
            .striped(true)
            .columns(Column::auto().at_least(40.0).resizable(true), Cells::HEADERS.len() - 1)
            .column(Column::remainder())
            .header(height, |mut header| {
                for title in Cells::HEADERS {
                    header.col(|ui| {
                        ui.strong(title);
                    });
                }
            })
            .body(|body| {
                body.rows(height, rows.len(), |mut row| {
                    for cell in &rows[row.index()].0 {
                        row.col(|ui| {
                            ui.label(cell);
                        });
                    }
                });
            });
    });
}

impl eframe::App for MarketDepthApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive();
        egui::TopBottomPanel::top("controls").show(context, |ui| self.controls(ui));
        egui::CentralPanel::default().show(context, |ui| {
            ui.columns(2, |columns| {
                side(&mut columns[0], "bid", "Bid", &self.bids);
                side(&mut columns[1], "ask", "Ask", &self.asks);
            });
        });
        // The tasks of the model wait for the next frame: nothing else wakes the window for them.
        context.request_repaint_after(POLL_PERIOD);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let result = self.model.close().and_then(|()| self.profiles.close());
        if let Err(error) = result {
            eprintln!("{error}");
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let symbol = std::env::args().nth(1).unwrap_or_else(|| DEFAULT_SYMBOL.to_owned());
    let fonts = fonts::system_fonts()?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DXFeed Market Depth")
            .with_inner_size([1200.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "DXFeedMarketDepthSample",
        options,
        Box::new(|creation| {
            creation.egui_ctx.set_fonts(fonts);
            Ok(Box::new(MarketDepthApp::new(creation.egui_ctx.clone(), symbol)?))
        }),
    )?;
    Ok(())
}
