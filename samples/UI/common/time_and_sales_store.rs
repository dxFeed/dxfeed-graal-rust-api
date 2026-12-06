//! The trades of the Time and Sales samples, kept apart from any window or terminal so that tests can check them.

use std::collections::BTreeMap;

use dxfeed_graal::event::{EventFlags, IndexedEvent, TimeAndSale};

/// The fields of a trade that the samples show, copied from a `TimeAndSale` event in the listener of the model, so
/// that the UI thread never touches the events of the SDK.
#[derive(Clone, Debug, PartialEq)]
pub struct TimeAndSaleRow {
    /// The time of the trade, in milliseconds since the Unix epoch.
    pub time: i64,
    /// The index of the event, which a later event with the same index replaces or removes.
    pub index: i64,
    /// The exchange code; `'\0'` if none.
    pub exchange_code: char,
    pub price: f64,
    pub size: f64,
    pub bid_price: f64,
    pub ask_price: f64,
    /// The sale conditions of the exchange; empty if none.
    pub sale_conditions: String,
    /// Whether the event removes the trade with its index.
    pub remove: bool,
}

impl TimeAndSaleRow {
    pub fn from_event(sale: &TimeAndSale) -> Self {
        TimeAndSaleRow {
            time: sale.time(),
            index: sale.index(),
            exchange_code: sale.exchange_code,
            price: sale.price,
            size: sale.size,
            bid_price: sale.bid_price,
            ask_price: sale.ask_price,
            sale_conditions: sale.exchange_sale_conditions.clone().unwrap_or_default(),
            remove: sale.event_flags().contains(EventFlags::REMOVE_EVENT),
        }
    }

    /// The exchange code as text: empty if there is none.
    pub fn exchange(&self) -> String {
        if self.exchange_code == '\0' {
            String::new()
        } else {
            self.exchange_code.to_string()
        }
    }
}

/// The trades of a symbol as the transactions of an `IndexedTxModel` bring them: a row per index, a later row with the
/// same index replaces it, a removal erases it, and a snapshot replaces everything. Only the rows with the greatest
/// indexes, at most the limit, stay.
pub struct TimeAndSalesStore {
    limit: usize,
    rows: BTreeMap<i64, TimeAndSaleRow>,
}

impl TimeAndSalesStore {
    pub fn new(limit: usize) -> Self {
        TimeAndSalesStore {
            limit,
            rows: BTreeMap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.rows.clear();
    }

    /// Applies one or several whole transactions of the model.
    pub fn apply(&mut self, rows: impl IntoIterator<Item = TimeAndSaleRow>, is_snapshot: bool) {
        if is_snapshot {
            self.rows.clear();
        }
        for row in rows {
            if row.remove {
                self.rows.remove(&row.index);
            } else {
                self.rows.insert(row.index, row);
            }
        }
        while self.rows.len() > self.limit {
            self.rows.pop_first();
        }
    }

    /// The rows from the oldest trade to the newest; trades of the same time go by index.
    pub fn rows(&self) -> Vec<TimeAndSaleRow> {
        let mut rows: Vec<_> = self.rows.values().cloned().collect();
        rows.sort_by_key(|row| (row.time, row.index));
        rows
    }
}
