//! The candles of the Candle Chart samples, kept apart from any window or terminal so that tests can check them.

use dxfeed_graal::event::{Candle, EventFlags, IndexedEvent};

/// The prices of a candle that the samples draw, copied from a `Candle` event in the listener of the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CandleRow {
    /// The start of the candle, in milliseconds since the Unix epoch.
    pub time: i64,
    /// The index of the event; the rows of a transaction apply in its order.
    pub index: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    /// Whether the event removes the candle of its time: a removal, or a candle without any price.
    pub remove: bool,
}

impl CandleRow {
    pub fn from_event(candle: &Candle) -> Self {
        let no_prices = [candle.open, candle.high, candle.low, candle.close]
            .iter()
            .all(|price| price.is_nan());
        CandleRow {
            time: candle.time(),
            index: candle.index(),
            open: candle.open,
            high: candle.high,
            low: candle.low,
            close: candle.close,
            remove: no_prices || candle.event_flags().contains(EventFlags::REMOVE_EVENT),
        }
    }

    /// Whether the candle closed at or above its open.
    pub fn is_rising(&self) -> bool {
        self.close >= self.open
    }
}

/// The candles of a symbol sorted by time, as the transactions of a `TimeSeriesTxModel` bring them: a snapshot
/// replaces them all; an update replaces the candle of its time, appends a newer one or inserts an older one; a removal
/// erases the candle of its time.
#[derive(Default)]
pub struct CandleList {
    candles: Vec<CandleRow>,
}

impl CandleList {
    pub fn clear(&mut self) {
        self.candles.clear();
    }

    /// Applies one or several whole transactions of the model.
    pub fn apply(&mut self, rows: impl IntoIterator<Item = CandleRow>, is_snapshot: bool) {
        let mut rows: Vec<_> = rows.into_iter().collect();
        rows.sort_by_key(|row| row.index);
        if is_snapshot {
            self.candles.clear();
        }
        for row in rows {
            if row.remove {
                self.candles.retain(|candle| candle.time != row.time);
            } else {
                self.update(row);
            }
        }
    }

    fn update(&mut self, row: CandleRow) {
        match self.candles.last_mut() {
            Some(last) if row.time == last.time => *last = row,
            Some(last) if row.time < last.time => {
                let at = self.candles.partition_point(|candle| candle.time < row.time);
                if self.candles[at].time == row.time {
                    self.candles[at] = row;
                } else {
                    self.candles.insert(at, row);
                }
            }
            _ => self.candles.push(row),
        }
    }

    /// The candles from the oldest to the newest.
    pub fn candles(&self) -> &[CandleRow] {
        &self.candles
    }
}
