//! A candlestick chart for the terminal. A candle takes a column, with a free column after it; its wick is `│` and its
//! body is made of `█`, `▀` and `▄`, so the body has the resolution of half a row. Rising candles are green, falling
//! ones red, and a price scale is on the right. It draws into any ratatui buffer, so that tests can render it without a
//! terminal.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

use crate::candle_list::CandleRow;

/// The columns a candle takes, its own and a free one.
const CANDLE_STEP: u16 = 2;
/// The rows between the prices of the scale.
const SCALE_STEP: u16 = 4;

pub const RISING: Color = Color::Green;
pub const FALLING: Color = Color::Red;

/// The candles that fit the width, the newest at the right.
pub struct CandleChart<'a> {
    /// The candles from the oldest to the newest.
    pub candles: &'a [CandleRow],
}

impl Widget for CandleChart<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        if area.is_empty() || self.candles.is_empty() {
            return;
        }
        // The scale needs the prices of the candles in view, and these depend on the width the scale leaves.
        let all = Prices::of(self.candles);
        let scale_width = (label(all.high).len().max(label(all.low).len()) + 1) as u16;
        let chart_width = area.width.saturating_sub(scale_width);
        let fit = usize::from(chart_width.div_ceil(CANDLE_STEP));
        let candles = &self.candles[self.candles.len().saturating_sub(fit)..];
        let prices = Prices::of(candles);
        let scale = Scale::new(prices, area.height);

        for (i, candle) in candles.iter().enumerate() {
            let x = area.x + i as u16 * CANDLE_STEP;
            let style = Style::new().fg(if candle.is_rising() { RISING } else { FALLING });
            let (wick_low, wick_high) = (scale.half(candle.low), scale.half(candle.high));
            let (body_low, body_high) = (
                scale.half(candle.open.min(candle.close)),
                scale.half(candle.open.max(candle.close)),
            );
            for row in 0..area.height {
                // The halves of the row, counted from the bottom of the chart.
                let (lower, upper) = (2 * row, 2 * row + 1);
                let in_body = |half| body_low <= half && half <= body_high;
                let symbol = match (in_body(lower), in_body(upper)) {
                    (true, true) => "█",
                    (false, true) => "▀",
                    (true, false) => "▄",
                    _ if wick_low <= upper && lower <= wick_high => "│",
                    _ => continue,
                };
                let y = area.bottom() - 1 - row;
                buffer[(x, y)].set_symbol(symbol).set_style(style);
            }
        }

        if chart_width == 0 {
            return;
        }
        let scale_x = area.x + chart_width + 1;
        for row in (0..area.height).step_by(usize::from(SCALE_STEP)) {
            let y = area.y + row;
            let price = scale.price(area.height - 1 - row);
            buffer.set_stringn(scale_x, y, label(price), usize::from(scale_width - 1), Style::new());
        }
    }
}

/// The lowest low and the highest high of candles.
#[derive(Clone, Copy)]
struct Prices {
    low: f64,
    high: f64,
}

impl Prices {
    fn of(candles: &[CandleRow]) -> Self {
        let low = candles.iter().map(|candle| candle.low).fold(f64::INFINITY, f64::min);
        let high = candles
            .iter()
            .map(|candle| candle.high)
            .fold(f64::NEG_INFINITY, f64::max);
        if low.is_finite() && high.is_finite() {
            Prices { low, high }
        } else {
            Prices { low: 0.0, high: 0.0 }
        }
    }
}

/// Maps prices to the halves of the rows of the chart and back.
struct Scale {
    prices: Prices,
    /// The number of halves of rows minus one: the half of the highest price.
    top: f64,
}

impl Scale {
    fn new(prices: Prices, height: u16) -> Self {
        Scale {
            prices,
            top: f64::from(2 * height - 1),
        }
    }

    /// The half of a row of a price, counted from the bottom; the middle of the chart if all the prices are the same.
    fn half(&self, price: f64) -> u16 {
        let range = self.prices.high - self.prices.low;
        let half = if range > 0.0 {
            (price - self.prices.low) / range * self.top
        } else {
            self.top / 2.0
        };
        half.round().clamp(0.0, self.top) as u16
    }

    /// The price in the middle of a row, counted from the bottom.
    fn price(&self, row: u16) -> f64 {
        let range = self.prices.high - self.prices.low;
        self.prices.low + range * (f64::from(2 * row) + 0.5) / self.top
    }
}

fn label(price: f64) -> String {
    format!("{price:.2}")
}
