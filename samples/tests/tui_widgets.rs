//! The screens of the terminal samples, rendered into a buffer without a terminal or a connection.

// The tests build the rows themselves, so the conversions from events stay unused here.
#[allow(dead_code)]
#[path = "../UI/common/candle_list.rs"]
mod candle_list;
#[path = "../Console/CandleChartConsoleSample/candle_widget.rs"]
mod candle_widget;
#[allow(dead_code)]
#[path = "../UI/common/time_and_sales_store.rs"]
mod time_and_sales_store;
#[path = "../Console/TimeAndSalesConsoleSample/trades_view.rs"]
mod trades_view;

use std::process::Command;

use candle_list::CandleRow;
use candle_widget::{CandleChart, FALLING, RISING};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;
use time_and_sales_store::{TimeAndSaleRow, TimeAndSalesStore};
use trades_view::TradesView;

fn render(widget: impl Widget, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    widget.render(area, &mut buffer);
    buffer
}

fn lines(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| (area.left()..area.right()).map(|x| buffer[(x, y)].symbol()).collect())
        .collect()
}

/// The symbols of a column of the buffer from the top, and the colours of the ones that are not blank.
fn column(buffer: &Buffer, x: u16) -> (Vec<String>, Vec<Color>) {
    let cells: Vec<_> = (0..buffer.area.height).map(|y| &buffer[(x, y)]).collect();
    let symbols = cells.iter().map(|cell| cell.symbol().to_owned()).collect();
    let colors = cells
        .iter()
        .filter(|cell| cell.symbol() != " ")
        .map(|cell| cell.fg)
        .collect();
    (symbols, colors)
}

fn trade(time: i64, index: i64, price: f64) -> TimeAndSaleRow {
    TimeAndSaleRow {
        time,
        index,
        exchange_code: 'Q',
        price,
        size: 100.0,
        bid_price: f64::NAN,
        ask_price: f64::NAN,
        sale_conditions: String::new(),
        remove: false,
    }
}

fn candle(open: f64, high: f64, low: f64, close: f64) -> CandleRow {
    CandleRow {
        time: 0,
        index: 0,
        open,
        high,
        low,
        close,
        remove: false,
    }
}

#[test]
fn the_trades_view_shows_the_header_and_the_trades_oldest_first() {
    let mut store = TimeAndSalesStore::new(30);
    store.apply(
        [trade(3_000, 3, 12.5), trade(1_000, 1, 10.5), trade(2_000, 2, 11.5)],
        true,
    );
    let rows = store.rows();
    let view = TradesView {
        symbol: "AAPL",
        description: "Apple Inc.",
        rows: &rows,
        log: "Connected",
    };
    let lines = lines(&render(view, 100, 7));

    assert!(lines[0].starts_with("AAPL  Apple Inc."), "{lines:#?}");
    for title in ["Time", "Index", "EX", "Price", "Size", "Bid", "Ask", "SC"] {
        assert!(lines[1].contains(title), "{lines:#?}");
    }
    let prices: Vec<_> = lines[2..5]
        .iter()
        .map(|line| ["10.5", "11.5", "12.5"].into_iter().find(|price| line.contains(price)))
        .collect();
    assert_eq!(prices, [Some("10.5"), Some("11.5"), Some("12.5")], "{lines:#?}");
    assert!(lines[2].contains(" Q "), "{lines:#?}");
    assert!(lines[6].starts_with("q or Esc: quit  Connected"), "{lines:#?}");
}

#[test]
fn the_trades_view_shows_the_newest_trades_that_fit() {
    let rows = [trade(1_000, 1, 10.5), trade(2_000, 2, 11.5), trade(3_000, 3, 12.5)];
    let view = TradesView {
        symbol: "AAPL",
        description: "",
        rows: &rows,
        log: "Connected",
    };
    // The title, the header, two trades and the hint.
    let lines = lines(&render(view, 100, 5));
    assert!(!lines.iter().any(|line| line.contains("10.5")), "{lines:#?}");
    assert!(lines[2].contains("11.5") && lines[3].contains("12.5"), "{lines:#?}");
}

#[test]
fn a_rising_candle_has_a_green_body_between_open_and_close_and_wicks_to_high_and_low() {
    // Five rows are ten halves: low 1 is half 0, open 2 half 2, close 4 half 7 and high 5 half 9.
    let candles = [candle(2.0, 5.0, 1.0, 4.0)];
    let buffer = render(CandleChart { candles: &candles }, 12, 5);
    let (symbols, colors) = column(&buffer, 0);
    assert_eq!(symbols, ["│", "█", "█", "█", "│"]);
    assert!(colors.iter().all(|color| *color == RISING), "{colors:?}");
    // The price scale on the right: the price in the middle of the row.
    let lines = lines(&buffer);
    assert!(lines[0].ends_with("4.78"), "{lines:#?}");
    assert!(lines[4].ends_with("1.22"), "{lines:#?}");
}

#[test]
fn a_falling_candle_is_red() {
    let candles = [candle(4.0, 5.0, 1.0, 2.0)];
    let (symbols, colors) = column(&render(CandleChart { candles: &candles }, 12, 5), 0);
    assert_eq!(symbols, ["│", "█", "█", "█", "│"]);
    assert!(colors.iter().all(|color| *color == FALLING), "{colors:?}");
}

#[test]
fn a_body_that_ends_in_the_middle_of_a_row_ends_with_a_half_block() {
    // Open 2.4 is half 3, the upper half of the second row from the bottom, and close 4 is half 7.
    let candles = [candle(2.4, 5.0, 1.0, 4.0)];
    let (symbols, _) = column(&render(CandleChart { candles: &candles }, 12, 5), 0);
    assert_eq!(symbols, ["│", "█", "█", "▀", "│"]);
    // Open 2 is half 2 and close 3.7 is half 6, the lower half of the second row from the top.
    let candles = [candle(2.0, 5.0, 1.0, 3.7)];
    let (symbols, _) = column(&render(CandleChart { candles: &candles }, 12, 5), 0);
    assert_eq!(symbols, ["│", "▄", "█", "█", "│"]);
}

#[test]
fn a_doji_has_a_body_of_one_cell() {
    // Open and close 3 are half 5, the upper half of the middle row.
    let candles = [candle(3.0, 5.0, 1.0, 3.0)];
    let (symbols, _) = column(&render(CandleChart { candles: &candles }, 12, 5), 0);
    assert_eq!(symbols, ["│", "│", "▀", "│", "│"]);
}

#[test]
fn the_chart_shows_the_newest_candles_that_fit() {
    // The scale takes six columns ("10.00" and a space), which leaves six for three candles.
    let mut candles = vec![candle(9.0, 10.0, 1.0, 2.0); 2];
    candles.extend([candle(2.0, 10.0, 1.0, 9.0); 3]);
    let buffer = render(CandleChart { candles: &candles }, 12, 5);
    for x in [0, 2, 4] {
        let (_, colors) = column(&buffer, x);
        assert!(
            !colors.is_empty() && colors.iter().all(|color| *color == RISING),
            "{x}: {colors:?}"
        );
    }
    for x in [1, 3, 5] {
        assert!(column(&buffer, x).1.is_empty(), "{x}");
    }
}

#[test]
fn a_flat_range_is_drawn_in_the_middle() {
    let candles = [candle(7.0, 7.0, 7.0, 7.0); 3];
    let buffer = render(CandleChart { candles: &candles }, 12, 5);
    let (symbols, _) = column(&buffer, 0);
    assert_eq!(symbols.iter().filter(|symbol| *symbol != " ").count(), 1, "{symbols:?}");
    assert!(lines(&buffer)[0].ends_with("7.00"));
}

#[test]
fn the_chart_of_no_candles_is_empty() {
    let buffer = render(CandleChart { candles: &[] }, 12, 5);
    assert!(lines(&buffer).iter().all(|line| line.trim().is_empty()));
}

#[test]
fn the_terminal_samples_print_their_usage() {
    for (sample, args) in [
        (env!("CARGO_BIN_EXE_TimeAndSalesConsoleSample"), &[][..]),
        (env!("CARGO_BIN_EXE_CandleChartConsoleSample"), &["--help"][..]),
    ] {
        let output = Command::new(sample).args(args).output().unwrap();
        assert!(output.status.success(), "{sample}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains("Usage:"),
            "{sample}: {output:?}"
        );
    }
}
