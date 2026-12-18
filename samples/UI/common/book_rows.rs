//! The rows of the order book and price level samples and their text, kept apart from any window so that tests can
//! check them.

// Each sample uses a part of the module.
#![allow(dead_code)]

use dxfeed_graal::event::{Order, OrderEvent};

/// The fields of an order that the market depth sample shows, copied from an `Order` event on the thread that reads the
/// model, so that the table does not touch the events of the SDK.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderRow {
    /// The time of the order, in milliseconds since the Unix epoch; 0 if unknown.
    pub time: i64,
    /// The exchange code; `'\0'` if none.
    pub exchange_code: char,
    /// The market maker or another aggregate key; empty if none.
    pub market_maker: String,
    pub price: f64,
    /// The size, with the lot size of the model applied.
    pub size: f64,
    /// The scope: Composite, Regional, Aggregate or Order.
    pub scope: String,
    /// The name of the source of the order.
    pub source: String,
}

impl OrderRow {
    pub fn from_order(order: &Order) -> Self {
        OrderRow {
            time: order.time(),
            exchange_code: order.exchange_code(),
            market_maker: order.market_maker().unwrap_or_default().into_owned(),
            price: order.price(),
            size: order.size(),
            scope: order.scope().to_string(),
            source: order.source().get_name().to_owned(),
        }
    }

    /// The rows of the first `limit` orders of a side.
    pub fn from_orders(orders: &[Order], limit: usize) -> Vec<OrderRow> {
        orders.iter().take(limit).map(OrderRow::from_order).collect()
    }
}

/// A price level of the price level book sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelRow {
    pub price: f64,
    pub size: f64,
}

/// A number in the fixed-point notation with the thousands separated: `47,184,000` or `1,234.50`, with at least
/// `min_decimals` and at most `max_decimals` decimals (the number is rounded to them; at most 9). Empty for a number
/// that is not finite, such as the price or the size of a removed order.
pub fn format_number(value: f64, min_decimals: usize, max_decimals: usize) -> String {
    if !value.is_finite() {
        return String::new();
    }
    let max_decimals = max_decimals.min(9);
    let min_decimals = min_decimals.min(max_decimals);
    let mut text = format!("{value:.max_decimals$}");
    let point = text.find('.');
    if let Some(point) = point {
        // Drop the trailing zeros, but keep min_decimals of the decimals; drop the point when nothing remains.
        let keep = point + 1 + min_decimals;
        while text.len() > keep && text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    let digits_begin = usize::from(text.starts_with('-'));
    let mut position = point.unwrap_or(text.len());
    while position > digits_begin + 3 {
        position -= 3;
        text.insert(position, ',');
    }
    // A value that rounds to zero must not show as "-0" or "-0.00".
    if text.starts_with('-') && !text.contains(|c: char| matches!(c, '1'..='9')) {
        text.remove(0);
    }
    text
}

/// The price of an order or a level: at least 2 and at most 6 decimals.
pub fn format_price(price: f64) -> String {
    format_number(price, 2, 6)
}

/// The size of an order or a level: whole numbers without decimals, a fractional size (of a crypto pair) with up to 8
/// decimals.
pub fn format_size(size: f64) -> String {
    format_number(size, 0, 8)
}

/// The exchange code as text: empty if there is none.
pub fn format_exchange(code: char) -> String {
    if code == '\0' { String::new() } else { code.to_string() }
}
