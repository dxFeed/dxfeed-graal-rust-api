//! Shows the last trades of a symbol (`TimeAndSale` events) and the description of the instrument (`Profile`) in a
//! window. The data feed is `DXFeed::get_instance`, configured by the `dxfeed.system.properties` file of the current
//! directory. Type a symbol and press Enter.
//!
//! A regional symbol such as `AAPL&Q` is used as it is for the trades, and its base symbol `AAPL` for the profile:
//! profiles are published for composite symbols only.
//!
//! Usage, from the directory of the sample: `cargo run -p dxfeed-graal-samples --features gui --bin
//! DXFeedTimeAndSalesSample`. It needs a display with OpenGL.

#[path = "../common/fonts.rs"]
mod fonts;
#[path = "../common/time_and_sales_store.rs"]
mod time_and_sales_store;

use std::sync::mpsc::{self, Receiver, Sender};

use dxfeed_graal::event::market_event_symbols::get_base_symbol;
use dxfeed_graal::event::{Profile, TimeAndSale};
use dxfeed_graal::model::IndexedTxModel;
use dxfeed_graal::{DXFeed, DXFeedSubscription, TimeFormat};
use eframe::egui;
use egui_extras::{Column, TableBuilder};
use time_and_sales_store::{TimeAndSaleRow, TimeAndSalesStore};

const NUMBER_OF_PRESENT_TRADES: usize = 30;
const INITIAL_SYMBOL: &str = "AAPL";

/// What the listeners hand to the UI thread.
enum Update {
    /// The trades of the model of the generation `generation`.
    Trades {
        generation: u64,
        rows: Vec<TimeAndSaleRow>,
        is_snapshot: bool,
    },
    /// The description of the profile of `symbol`.
    Description { symbol: String, description: String },
}

/// A row as the table shows it.
struct Cells([String; 8]);

impl Cells {
    const HEADERS: [&'static str; 8] = ["Time", "Index", "EX", "Price", "Size", "Bid", "Ask", "SC"];

    fn new(row: &TimeAndSaleRow) -> Self {
        let time = TimeFormat::DEFAULT.with_millis().format(row.time);
        Cells([
            time.unwrap_or_else(|_| row.time.to_string()),
            row.index.to_string(),
            row.exchange().to_owned(),
            number(row.price),
            number(row.size),
            number(row.bid_price),
            number(row.ask_price),
            row.sale_conditions.clone(),
        ])
    }
}

fn number(value: f64) -> String {
    if value.is_nan() {
        String::new()
    } else {
        value.to_string()
    }
}

struct TimeAndSalesApp {
    feed: &'static DXFeed,
    profiles: DXFeedSubscription<Profile>,
    model: Option<IndexedTxModel<TimeAndSale>>,
    store: TimeAndSalesStore,
    cells: Vec<Cells>,
    sender: Sender<Update>,
    receiver: Receiver<Update>,
    context: egui::Context,
    /// The text of the symbol field, applied on Enter or when the field loses the focus.
    symbol_text: String,
    symbol: String,
    profile_symbol: String,
    description: String,
    /// Changes with each symbol: the UI thread drops the updates of the models of the previous symbols.
    generation: u64,
    error: Option<String>,
}

impl TimeAndSalesApp {
    fn new(context: egui::Context) -> dxfeed_graal::Result<Self> {
        let feed = DXFeed::get_instance()?;
        let (sender, receiver) = mpsc::channel();
        let profiles = feed.create_subscription::<Profile>()?;
        let (profile_sender, profile_context) = (sender.clone(), context.clone());
        profiles.add_event_listener(move |profiles| {
            for profile in profiles {
                let Some(description) = profile.description() else {
                    continue;
                };
                let update = Update::Description {
                    symbol: profile.symbol().into_owned(),
                    description: description.into_owned(),
                };
                if profile_sender.send(update).is_ok() {
                    profile_context.request_repaint();
                }
            }
        })?;
        let mut app = TimeAndSalesApp {
            feed,
            profiles,
            model: None,
            store: TimeAndSalesStore::new(NUMBER_OF_PRESENT_TRADES),
            cells: Vec::new(),
            sender,
            receiver,
            context,
            symbol_text: INITIAL_SYMBOL.to_owned(),
            symbol: String::new(),
            profile_symbol: String::new(),
            description: String::new(),
            generation: 0,
            error: None,
        };
        app.on_symbol_changed();
        Ok(app)
    }

    /// Replaces the model of the previous symbol with one for the symbol in the field. An empty symbol clears the
    /// window and subscribes to nothing.
    fn on_symbol_changed(&mut self) {
        let symbol = self.symbol_text.trim().to_owned();
        if symbol == self.symbol && self.model.is_some() {
            return;
        }
        // Dropping the model closes it; it waits for a running call of its listener, which takes no lock of the UI.
        self.model = None;
        self.symbol = symbol;
        self.generation += 1;
        self.error = None;
        self.store.clear();
        self.cells.clear();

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
        if self.symbol.is_empty() {
            return;
        }

        let (sender, context, generation) = (self.sender.clone(), self.context.clone(), self.generation);
        let model = IndexedTxModel::<TimeAndSale>::new_builder()
            .with_feed(self.feed)
            .with_symbol(self.symbol.as_str())
            .with_batch_processing(true)
            .with_snapshot_processing(true)
            .with_listener(move |_source, sales, is_snapshot| {
                let rows = sales.map(|sale| TimeAndSaleRow::from_event(&sale.to_owned())).collect();
                let update = Update::Trades {
                    generation,
                    rows,
                    is_snapshot,
                };
                if sender.send(update).is_ok() {
                    context.request_repaint();
                }
            })
            .build();
        match model {
            Ok(model) => self.model = Some(model),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn report(&mut self, result: dxfeed_graal::Result<()>) {
        if let Err(error) = result {
            self.error = Some(error.to_string());
        }
    }

    /// Applies what the listeners sent since the last frame.
    fn receive(&mut self) {
        let mut changed = false;
        while let Ok(update) = self.receiver.try_recv() {
            match update {
                Update::Trades {
                    generation,
                    rows,
                    is_snapshot,
                } if generation == self.generation => {
                    self.store.apply(rows, is_snapshot);
                    changed = true;
                }
                Update::Trades { .. } => {}
                Update::Description { symbol, description } => {
                    if symbol == self.profile_symbol {
                        self.description = description;
                    }
                }
            }
        }
        if changed {
            self.cells = self.store.rows().iter().map(Cells::new).collect();
        }
    }
}

impl eframe::App for TimeAndSalesApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive();
        egui::TopBottomPanel::top("symbol").show(context, |ui| {
            ui.horizontal(|ui| {
                ui.label("Symbol:");
                let field = egui::TextEdit::singleline(&mut self.symbol_text).desired_width(180.0);
                // Enter takes the focus away from the field too.
                if ui.add(field).lost_focus() {
                    self.on_symbol_changed();
                }
                ui.label(&self.description);
            });
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        });
        egui::CentralPanel::default().show(context, |ui| {
            // The cells do not wrap: the columns take the width of their text.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
            TableBuilder::new(ui)
                .striped(true)
                .stick_to_bottom(true)
                .columns(Column::auto().at_least(60.0).resizable(true), Cells::HEADERS.len() - 1)
                .column(Column::remainder())
                .header(height, |mut header| {
                    for title in Cells::HEADERS {
                        header.col(|ui| {
                            ui.strong(title);
                        });
                    }
                })
                .body(|body| {
                    body.rows(height, self.cells.len(), |mut row| {
                        for cell in &self.cells[row.index()].0 {
                            row.col(|ui| {
                                ui.label(cell);
                            });
                        }
                    });
                });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.model = None;
        if let Err(error) = self.profiles.close() {
            eprintln!("{error}");
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fonts = fonts::system_fonts()?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DXFeed Time & Sales")
            .with_inner_size([800.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "DXFeedTimeAndSalesSample",
        options,
        Box::new(|creation| {
            creation.egui_ctx.set_fonts(fonts);
            Ok(Box::new(TimeAndSalesApp::new(creation.egui_ctx.clone())?))
        }),
    )?;
    Ok(())
}
