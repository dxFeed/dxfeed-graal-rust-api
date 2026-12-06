//! Draws the candles of a candle symbol (`Candle` events) from a from-time as a candlestick chart in a window. The data
//! feed is `DXFeed::get_instance`, configured by the `dxfeed.system.properties` file of the current directory. Type a
//! candle symbol such as `AAPL{=d}` and a from-time such as `20260101` and press Enter; an unparsable from-time means
//! from the beginning. Drag to pan, scroll or Ctrl+scroll to zoom, double-click to fit the candles.
//!
//! Usage, from the directory of the sample: `cargo run -p dxfeed-graal-samples --features gui --bin
//! DXFeedCandleChartSample`. It needs a display with OpenGL.

#[path = "../common/candle_list.rs"]
mod candle_list;
#[path = "../common/fonts.rs"]
mod fonts;

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{SystemTime, UNIX_EPOCH};

use candle_list::{CandleList, CandleRow};
use dxfeed_graal::event::{Candle, CandleSymbol};
use dxfeed_graal::model::TimeSeriesTxModel;
use dxfeed_graal::{DXFeed, TimeFormat};
use eframe::egui::{self, Color32, Stroke};
use egui_plot::{BoxElem, BoxPlot, BoxSpread, HPlacement, Plot};

const INITIAL_SYMBOL: &str = "AAPL{=d}";
const DAY: f64 = 86_400_000.0;

/// The candles of the model of the generation `generation`, as the listener hands them to the UI thread.
struct Update {
    generation: u64,
    rows: Vec<CandleRow>,
    is_snapshot: bool,
}

struct CandleChartApp {
    feed: &'static DXFeed,
    model: Option<TimeSeriesTxModel<Candle>>,
    candles: CandleList,
    /// The width of a candle on the time axis, in days: 0.8 of the candle period.
    candle_width: f64,
    sender: Sender<Update>,
    receiver: Receiver<Update>,
    context: egui::Context,
    /// The texts of the fields, applied on Enter or when a field loses the focus.
    symbol_text: String,
    from_time_text: String,
    symbol: String,
    /// The from-time the model fetches from, in milliseconds since the Unix epoch.
    from_time: i64,
    /// Changes with each symbol: the UI thread drops the updates of the models of the previous symbols.
    generation: u64,
    /// A snapshot arrived: the next frame fits the chart to the candles.
    fit: bool,
    error: Option<String>,
}

impl CandleChartApp {
    fn new(context: egui::Context) -> dxfeed_graal::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let mut app = CandleChartApp {
            feed: DXFeed::get_instance()?,
            model: None,
            candles: CandleList::default(),
            candle_width: 0.8,
            sender,
            receiver,
            context,
            symbol_text: INITIAL_SYMBOL.to_owned(),
            from_time_text: six_months_ago(),
            symbol: String::new(),
            from_time: 0,
            generation: 0,
            fit: false,
            error: None,
        };
        app.on_symbol_changed();
        Ok(app)
    }

    /// Replaces the model of the previous symbol with one for the symbol in the field, from the from-time in its
    /// field. An empty symbol clears the chart and subscribes to nothing.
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
        self.candles.clear();
        if self.symbol.is_empty() {
            return;
        }
        if let Err(error) = self.build_model() {
            self.error = Some(error.to_string());
        }
    }

    fn build_model(&mut self) -> dxfeed_graal::Result<()> {
        let symbol = CandleSymbol::value_of(&self.symbol)?;
        let period = symbol.get_period().get_period_interval_millis();
        self.candle_width = if period > 0 { 0.8 * period as f64 / DAY } else { 0.8 };
        self.from_time = self.parsed_from_time();
        let (sender, context, generation) = (self.sender.clone(), self.context.clone(), self.generation);
        let model = TimeSeriesTxModel::<Candle>::new_builder()
            .with_feed(self.feed)
            .with_symbol(symbol)
            .with_from_time(self.from_time)
            .with_snapshot_processing(true)
            .with_listener(move |_source, candles, is_snapshot| {
                let rows = candles
                    .map(|candle| CandleRow::from_event(&candle.to_owned()))
                    .collect();
                let update = Update {
                    generation,
                    rows,
                    is_snapshot,
                };
                if sender.send(update).is_ok() {
                    context.request_repaint();
                }
            })
            .build()?;
        self.model = Some(model);
        Ok(())
    }

    /// Fetches the candles of the current model from the from-time in the field, unless it is the one already fetched,
    /// so that leaving the field unchanged keeps the zoom; builds the model if there is none.
    fn on_from_time_changed(&mut self) {
        let from_time = self.parsed_from_time();
        match &self.model {
            Some(_) if from_time == self.from_time => {}
            Some(model) => {
                self.from_time = from_time;
                if let Err(error) = model.set_from_time(from_time) {
                    self.error = Some(error.to_string());
                }
            }
            None => self.on_symbol_changed(),
        }
    }

    /// The from-time in the field, in milliseconds since the Unix epoch; 0, from the beginning, if it does not parse.
    fn parsed_from_time(&self) -> i64 {
        let text = self.from_time_text.trim();
        if text.is_empty() {
            return 0;
        }
        TimeFormat::DEFAULT.parse(text).unwrap_or(0)
    }

    /// Applies what the listener sent since the last frame.
    fn receive(&mut self) {
        while let Ok(update) = self.receiver.try_recv() {
            if update.generation == self.generation {
                self.candles.apply(update.rows, update.is_snapshot);
                self.fit |= update.is_snapshot;
            }
        }
    }

    fn boxes(&self) -> Vec<BoxElem> {
        let rising = Color32::from_rgb(0x26, 0xa6, 0x9a);
        let falling = Color32::from_rgb(0xef, 0x53, 0x50);
        self.candles
            .candles()
            .iter()
            .map(|candle| {
                let color = if candle.is_rising() { rising } else { falling };
                let (bottom, top) = (candle.open.min(candle.close), candle.open.max(candle.close));
                BoxElem::new(
                    candle.time as f64 / DAY,
                    BoxSpread::new(candle.low, bottom, candle.close, top, candle.high),
                )
                .box_width(self.candle_width)
                .whisker_width(0.0)
                .fill(color)
                .stroke(Stroke::new(1.0_f32, color))
            })
            .collect()
    }
}

/// The date six months before today, as `yyyyMMdd` in the default time zone; the day is the last one of the month if
/// that month is shorter.
fn six_months_ago() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let Ok(today) = TimeFormat::DEFAULT.format(now) else {
        return String::new();
    };
    let field = |range: std::ops::Range<usize>| today.get(range).and_then(|s| s.parse::<u32>().ok()).unwrap_or(1);
    let (year, month, day) = (field(0..4), field(4..6), field(6..8));
    let (year, month) = if month > 6 {
        (year, month - 6)
    } else {
        (year - 1, month + 6)
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    format!("{year:04}{month:02}{:02}", day.min(days))
}

/// The label of a time on the axis, in days since the Unix epoch: the date, with the time when the axis spans less than
/// a few days.
fn time_label(days: f64, span: f64) -> String {
    let Ok(text) = TimeFormat::DEFAULT.format((days * DAY).round() as i64) else {
        return String::new();
    };
    // yyyyMMdd-HHmmss
    let (date, time) = text.split_once('-').unwrap_or((&text, ""));
    let date = match (date.get(0..4), date.get(4..6), date.get(6..8)) {
        (Some(y), Some(m), Some(d)) => format!("{y}-{m}-{d}"),
        _ => date.to_owned(),
    };
    match time.get(0..2).zip(time.get(2..4)) {
        Some((h, m)) if span < 3.0 => format!("{date} {h}:{m}"),
        _ => date,
    }
}

impl eframe::App for CandleChartApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive();
        egui::TopBottomPanel::top("fields").show(context, |ui| {
            ui.horizontal(|ui| {
                ui.label("Symbol:");
                let symbol = egui::TextEdit::singleline(&mut self.symbol_text).desired_width(180.0);
                // Enter takes the focus away from the field too.
                if ui.add(symbol).lost_focus() {
                    self.on_symbol_changed();
                }
                ui.label("From time:");
                let from_time = egui::TextEdit::singleline(&mut self.from_time_text).desired_width(140.0);
                if ui.add(from_time).lost_focus() {
                    self.on_from_time_changed();
                }
            });
            if let Some(error) = &self.error {
                ui.colored_label(ui.visuals().error_fg_color, error);
            }
        });
        egui::CentralPanel::default().show(context, |ui| {
            let boxes = self.boxes();
            let fit = std::mem::take(&mut self.fit);
            Plot::new("candles")
                .y_axis_position(HPlacement::Right)
                .y_axis_label("Price")
                .x_axis_formatter(|mark, range| time_label(mark.value, range.end() - range.start()))
                .label_formatter(|_, point| format!("{}\n{:.2}", time_label(point.x, 0.0), point.y))
                .show(ui, |plot| {
                    if fit {
                        plot.set_auto_bounds(true);
                    }
                    plot.box_plot(BoxPlot::new("Candles", boxes).element_formatter(Box::new(|candle, _| {
                        // The median is the close; the open is the other end of the body.
                        let spread = &candle.spread;
                        let open = if spread.median == spread.quartile3 {
                            spread.quartile1
                        } else {
                            spread.quartile3
                        };
                        format!(
                            "{}\nOpen {open:.2}\nHigh {:.2}\nLow {:.2}\nClose {:.2}",
                            time_label(candle.argument, 0.0),
                            spread.upper_whisker,
                            spread.lower_whisker,
                            spread.median
                        )
                    })));
                });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.model = None;
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let fonts = fonts::system_fonts()?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DXFeed Candle Chart")
            .with_inner_size([1000.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "DXFeedCandleChartSample",
        options,
        Box::new(|creation| {
            creation.egui_ctx.set_fonts(fonts);
            Ok(Box::new(CandleChartApp::new(creation.egui_ctx.clone())?))
        }),
    )?;
    Ok(())
}
