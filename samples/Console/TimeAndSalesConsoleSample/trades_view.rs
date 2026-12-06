//! The screen of `TimeAndSalesConsoleSample`: the symbol and the description of the instrument, the trades as a table
//! and a hint how to quit with the last message of the log. It draws into any ratatui buffer, so that tests can render it without a terminal.

use dxfeed_graal::TimeFormat;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Row, Table, Widget};

use crate::time_and_sales_store::TimeAndSaleRow;

const HEADERS: [&str; 8] = ["Time", "Index", "EX", "Price", "Size", "Bid", "Ask", "SC"];
const WIDTHS: [Constraint; 8] = [
    Constraint::Length(19),
    Constraint::Length(19),
    Constraint::Length(2),
    Constraint::Length(10),
    Constraint::Length(8),
    Constraint::Length(10),
    Constraint::Length(10),
    Constraint::Fill(1),
];

pub struct TradesView<'a> {
    pub symbol: &'a str,
    pub description: &'a str,
    /// The trades from the oldest to the newest.
    pub rows: &'a [TimeAndSaleRow],
    /// The last message of the log of the SDK.
    pub log: &'a str,
}

impl Widget for TradesView<'_> {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let [title, table, footer] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1)]).areas(area);
        Line::from(vec![self.symbol.bold(), "  ".into(), self.description.into()]).render(title, buffer);

        // The table shows the newest trades that fit under its header.
        let fit = usize::from(table.height.saturating_sub(1));
        let rows = &self.rows[self.rows.len().saturating_sub(fit)..];
        Table::new(rows.iter().map(|row| Row::new(cells(row))), WIDTHS)
            .header(Row::new(HEADERS).style(Style::new().bold()))
            .column_spacing(1)
            .render(table, buffer);

        Line::from(vec!["q or Esc: quit  ".dim(), self.log.dim()]).render(footer, buffer);
    }
}

/// The texts of the columns of a trade.
fn cells(row: &TimeAndSaleRow) -> [String; 8] {
    let time = TimeFormat::DEFAULT.with_millis().format(row.time);
    [
        time.unwrap_or_else(|_| row.time.to_string()),
        row.index.to_string(),
        row.exchange(),
        number(row.price),
        number(row.size),
        number(row.bid_price),
        number(row.ask_price),
        row.sale_conditions.clone(),
    ]
}

fn number(value: f64) -> String {
    if value.is_nan() {
        String::new()
    } else {
        value.to_string()
    }
}
