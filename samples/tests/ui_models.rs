//! The trades and candles that the window and terminal samples show, checked without a window or a connection.

#[path = "../UI/common/book_rows.rs"]
mod book_rows;
#[path = "../UI/common/candle_list.rs"]
mod candle_list;
#[path = "../UI/common/dates.rs"]
mod dates;
#[path = "../UI/common/time_and_sales_store.rs"]
mod time_and_sales_store;

use candle_list::{CandleList, CandleRow};
use dxfeed_graal::event::{Candle, EventFlags, TimeAndSale};
use time_and_sales_store::{TimeAndSaleRow, TimeAndSalesStore};

fn trade(time: i64, index: i64, price: f64) -> TimeAndSaleRow {
    TimeAndSaleRow {
        time,
        index,
        exchange_code: 'Q',
        price,
        size: 1.0,
        bid_price: price - 0.5,
        ask_price: price + 0.5,
        sale_conditions: String::new(),
        remove: false,
    }
}

fn removal(index: i64) -> TimeAndSaleRow {
    TimeAndSaleRow {
        remove: true,
        ..trade(0, index, f64::NAN)
    }
}

fn indexes(store: &TimeAndSalesStore) -> Vec<i64> {
    store.rows().iter().map(|row| row.index).collect()
}

#[test]
fn a_snapshot_keeps_the_greatest_indexes_oldest_first() {
    let mut store = TimeAndSalesStore::new(30);
    // Index 0 is the newest trade by time, so the presentation order differs from the order of the indexes.
    store.apply((0..40).map(|i| trade(if i == 0 { 1000 } else { i }, i, 1.0)), true);
    let expected: Vec<_> = (10..40).collect();
    assert_eq!(indexes(&store), expected);

    store.apply([trade(5, 41, 1.0)], false);
    let rows = store.rows();
    assert_eq!(rows.len(), 30);
    assert_eq!(rows[0].index, 41, "the oldest by time comes first");
    assert!(!rows.iter().any(|row| row.index == 10), "the least index goes");
}

#[test]
fn trades_of_the_same_time_go_by_index() {
    let mut store = TimeAndSalesStore::new(30);
    store.apply([trade(7, 3, 1.0), trade(7, 1, 1.0), trade(6, 2, 1.0)], true);
    assert_eq!(indexes(&store), [2, 1, 3]);
}

#[test]
fn a_later_row_replaces_and_a_removal_erases() {
    let mut store = TimeAndSalesStore::new(30);
    store.apply([trade(1, 1, 10.0), trade(2, 2, 20.0)], true);
    store.apply([trade(1, 1, 11.0)], false);
    assert_eq!(store.rows()[0].price, 11.0);

    store.apply([removal(2)], false);
    assert_eq!(indexes(&store), [1]);

    store.apply([removal(99)], false);
    assert_eq!(indexes(&store), [1]);
}

#[test]
fn a_snapshot_replaces_everything_and_an_empty_one_clears() {
    let mut store = TimeAndSalesStore::new(30);
    store.apply([trade(1, 1, 1.0), trade(2, 2, 1.0)], true);
    store.apply([trade(3, 3, 1.0)], true);
    assert_eq!(indexes(&store), [3]);

    store.apply([], true);
    assert!(store.rows().is_empty());

    store.apply([trade(4, 4, 1.0)], false);
    store.clear();
    assert!(store.rows().is_empty());
}

#[test]
fn a_zero_limit_keeps_nothing() {
    let mut store = TimeAndSalesStore::new(0);
    store.apply([trade(1, 1, 1.0)], true);
    assert!(store.rows().is_empty());
}

#[test]
fn a_trade_row_copies_the_event() {
    let mut sale = TimeAndSale::new("AAPL");
    sale.set_time(1_700_000_000_123);
    sale.set_sequence(5).unwrap();
    sale.exchange_code = 'Q';
    sale.price = 10.5;
    sale.size = 100.0;
    sale.bid_price = 10.0;
    sale.ask_price = 11.0;
    sale.exchange_sale_conditions = Some("@T".to_owned());
    let row = TimeAndSaleRow::from_event(&sale);
    assert_eq!(row.time, 1_700_000_000_123);
    assert_eq!(row.index, (1_700_000_000 << 32) | (123 << 22) | 5);
    assert_eq!(
        (row.price, row.size, row.bid_price, row.ask_price),
        (10.5, 100.0, 10.0, 11.0)
    );
    assert_eq!(row.exchange(), "Q");
    assert_eq!(row.sale_conditions, "@T");
    assert!(!row.remove);

    sale.exchange_code = '\0';
    sale.exchange_sale_conditions = None;
    sale.event_flags = EventFlags::REMOVE_EVENT;
    let row = TimeAndSaleRow::from_event(&sale);
    assert_eq!(row.exchange(), "");
    assert_eq!(row.sale_conditions, "");
    assert!(row.remove);
}

fn candle(time: i64, close: f64) -> CandleRow {
    CandleRow {
        time,
        index: time << 32,
        open: 1.0,
        high: close.max(1.0) + 1.0,
        low: close.min(1.0) - 1.0,
        close,
        remove: false,
    }
}

fn candle_removal(time: i64) -> CandleRow {
    CandleRow {
        remove: true,
        ..candle(time, f64::NAN)
    }
}

fn times(list: &CandleList) -> Vec<i64> {
    list.candles().iter().map(|candle| candle.time).collect()
}

#[test]
fn a_candle_snapshot_replaces_the_list_in_order_and_drops_removals() {
    let mut list = CandleList::default();
    list.apply([candle(9, 1.0)], true);
    list.apply(
        [candle(3, 1.0), candle(1, 1.0), candle_removal(2), candle(2, 1.0)],
        true,
    );
    // The rows apply in the order of their indexes: the removal of 2 and the candle of 2 share an index, and the
    // stable sort keeps the removal first.
    assert_eq!(times(&list), [1, 2, 3]);

    list.apply([], true);
    assert!(list.candles().is_empty());
}

#[test]
fn candle_updates_replace_append_insert_and_remove() {
    let mut list = CandleList::default();
    list.apply([candle(10, 1.0), candle(20, 1.0), candle(30, 1.0)], true);

    list.apply([candle(30, 5.0)], false);
    assert_eq!(times(&list), [10, 20, 30]);
    assert_eq!(list.candles()[2].close, 5.0);

    list.apply([candle(40, 1.0)], false);
    assert_eq!(times(&list), [10, 20, 30, 40]);

    list.apply([candle(15, 1.0), candle(5, 1.0)], false);
    assert_eq!(times(&list), [5, 10, 15, 20, 30, 40]);

    list.apply([candle(20, 7.0)], false);
    assert_eq!(times(&list), [5, 10, 15, 20, 30, 40]);
    assert_eq!(list.candles()[3].close, 7.0);

    list.apply([candle_removal(15), candle_removal(99)], false);
    assert_eq!(times(&list), [5, 10, 20, 30, 40]);

    list.clear();
    list.apply([candle(1, 1.0)], false);
    assert_eq!(times(&list), [1]);
}

#[test]
fn a_candle_row_copies_the_event() {
    let mut event = Candle::new("AAPL{=d}");
    event.set_time(1_700_000_000_000);
    event.open = 1.0;
    event.high = 3.0;
    event.low = 0.5;
    event.close = 2.0;
    let row = CandleRow::from_event(&event);
    assert_eq!(row.time, 1_700_000_000_000);
    assert_eq!((row.open, row.high, row.low, row.close), (1.0, 3.0, 0.5, 2.0));
    assert!(row.is_rising());
    assert!(!row.remove);

    event.close = 0.9;
    assert!(!CandleRow::from_event(&event).is_rising());

    event.event_flags = EventFlags::REMOVE_EVENT;
    assert!(CandleRow::from_event(&event).remove);

    // A candle without any price is a removal too.
    let mut empty = Candle::new("AAPL{=d}");
    empty.set_time(1_700_000_000_000);
    assert!(CandleRow::from_event(&empty).remove);
}

#[test]
fn six_months_before_keeps_the_day_or_takes_the_last_one_of_a_shorter_month() {
    assert_eq!(dates::six_months_before("20261206-120000"), "20260606");
    assert_eq!(dates::six_months_before("20260315"), "20250915");
    assert_eq!(dates::six_months_before("20260831"), "20260228");
    assert_eq!(dates::six_months_before("20240831"), "20240229");
    assert_eq!(dates::six_months_before("20261231"), "20260630");
    assert_eq!(dates::six_months_before("20260615"), "20251215");
    assert_eq!(dates::six_months_before("20260731"), "20260131");

    let ago = dates::six_months_ago();
    assert_eq!(ago.len(), 8, "{ago}");
    assert!(ago.bytes().all(|b| b.is_ascii_digit()), "{ago}");
}

#[test]
fn an_empty_or_unparsable_from_time_means_from_the_beginning() {
    assert_eq!(dates::parse_from_time(""), 0);
    assert_eq!(dates::parse_from_time("  "), 0);
    assert_eq!(dates::parse_from_time("not a time"), 0);
    let from_time = dates::parse_from_time("20260101");
    assert!(from_time > 0);
    assert_eq!(dates::parse_from_time(" 20260101 "), from_time);
}

#[test]
fn numbers_have_the_thousands_separated_and_the_decimals_bounded() {
    use book_rows::format_number;

    assert_eq!(format_number(47_184_000.0, 0, 8), "47,184,000");
    assert_eq!(format_number(1234.5, 2, 6), "1,234.50");
    assert_eq!(format_number(0.123_456_789, 0, 8), "0.12345679");
    assert_eq!(format_number(-1_234_567.25, 0, 2), "-1,234,567.25");
    assert_eq!(format_number(999.999, 2, 2), "1,000.00");
    assert_eq!(format_number(100.0, 0, 8), "100");
    assert_eq!(format_number(-0.000_1, 2, 2), "0.00");
    assert_eq!(format_number(5.0, 4, 2), "5.00");
    assert_eq!(format_number(1.0, 0, 20), "1");
    assert_eq!(format_number(f64::NAN, 2, 6), "");
    assert_eq!(format_number(f64::INFINITY, 2, 6), "");
}

#[test]
fn prices_sizes_and_exchanges_are_formatted_for_the_tables() {
    use book_rows::{format_exchange, format_price, format_size};

    assert_eq!(format_price(187.5), "187.50");
    assert_eq!(format_price(0.000_012_5), "0.000013");
    assert_eq!(format_size(1500.0), "1,500");
    assert_eq!(format_size(0.25), "0.25");
    assert_eq!(format_exchange('Q'), "Q");
    assert_eq!(format_exchange('\0'), "");
}

#[test]
fn an_order_row_copies_the_fields_of_the_order() {
    use book_rows::OrderRow;
    use dxfeed_graal::event::{Order, OrderSource, Scope, Side};

    let mut order = Order::new("AAPL");
    order.index = 7;
    order.set_source(OrderSource::NTV).unwrap();
    order.set_scope(Scope::Order);
    order.set_order_side(Side::Buy);
    order.set_exchange_code('Q').unwrap();
    order.market_maker = Some("NSDQ".into());
    order.price = 187.5;
    order.size = 300.0;

    let row = OrderRow::from_order(&order);
    assert_eq!(row.exchange_code, 'Q');
    assert_eq!(row.market_maker, "NSDQ");
    assert_eq!((row.price, row.size), (187.5, 300.0));
    assert_eq!(row.scope, Scope::Order.to_string());
    assert_eq!(row.source, "NTV");

    let rows = OrderRow::from_orders(&[order.clone(), order.clone(), order], 2);
    assert_eq!(rows.len(), 2);
}
