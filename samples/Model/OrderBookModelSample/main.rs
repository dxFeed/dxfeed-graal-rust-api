//! Prints the order book of a symbol that `OrderBookModel` builds: the composite, regional, aggregate and individual
//! orders chosen by a filter, with the lot size applied.
//!
//! Without `--address` the sample publishes a few orders to a local hub and prints the book with the filter COMPOSITE
//! and then with `--filter`, so it runs offline. With `--address` it prints the best orders of the book on each change
//! until Ctrl+C or the end of `--duration`:
//! `cargo run --bin OrderBookModelSample -- --address demo.dxfeed.com:7300 --symbol AAPL --depth 5`.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use dxfeed_graal::event::{Event, Order, OrderSource, Scope, Side};
use dxfeed_graal::model::{OrderBookModel, OrderBookModelFilter};
use dxfeed_graal::{DXEndpoint, DXPublisher, Role};

const USAGE: &str = r#"
Usage:
OrderBookModelSample [--address <address>] [--symbol <symbol>] [--filter <filter>] [--lot-size <n>]
                     [--depth <n>] [--duration <seconds>]

Where:
    --address  - The address to connect to (e.g. demo.dxfeed.com:7300); without it the sample publishes
                 a few orders to a local hub.
    --symbol   - The symbol of the book (BOOK-SAMPLE by default).
    --filter   - The filter: COMPOSITE, REGIONAL, AGGREGATE, ORDER, COMPOSITE_REGIONAL,
                 COMPOSITE_REGIONAL_AGGREGATE or ALL (the default).
    --lot-size - The lot size, the multiplier of the sizes of composite, regional and aggregate orders
                 (1 by default).
    --depth    - How many orders of each side to print (10 by default).
    --duration - How long to run with --address, in seconds; 0, the default, runs until Ctrl+C.

Examples:
    OrderBookModelSample
    OrderBookModelSample --address demo.dxfeed.com:7300 --symbol AAPL --filter COMPOSITE_REGIONAL --depth 5"#;

/// The arguments of the sample.
struct Options {
    address: Option<String>,
    symbol: String,
    filter: OrderBookModelFilter,
    lot_size: i32,
    depth: usize,
    duration: u64,
}

impl Options {
    /// The options of the arguments; `None` if an argument is unknown, lacks its value or has a wrong one.
    fn parse(args: &[String]) -> Option<Options> {
        let mut options = Options {
            address: None,
            symbol: "BOOK-SAMPLE".to_owned(),
            filter: OrderBookModelFilter::All,
            lot_size: 1,
            depth: 10,
            duration: 0,
        };
        for pair in args.chunks(2) {
            let [name, value] = pair else { return None };
            match name.as_str() {
                "--address" => options.address = Some(value.clone()),
                "--symbol" => options.symbol = value.clone(),
                "--filter" => options.filter = value.parse().ok()?,
                "--lot-size" => options.lot_size = value.parse().ok().filter(|lot_size| *lot_size >= 1)?,
                "--depth" => options.depth = value.parse().ok()?,
                "--duration" => options.duration = value.parse().ok()?,
                _ => return None,
            }
        }
        Some(options)
    }
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(options) = Options::parse(&args) else {
        println!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // The message of an error may contain the address, and with it a login or a token.
            let mut message = error.to_string();
            if let Some(address) = options.address.as_deref().filter(|address| !address.is_empty()) {
                message = message.replace(address, "<address>");
            }
            eprintln!("The sample failed: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &Options) -> Result<()> {
    let model = OrderBookModel::new()?;
    model.set_filter(options.filter)?;
    model.set_lot_size(options.lot_size)?;
    model.set_symbol(Some(&options.symbol))?;
    match &options.address {
        None => run_offline(&model, options)?,
        Some(address) => run_online(&model, address, options)?,
    }
    model.close()?;
    Ok(())
}

/// Prints the best orders of the book on each change until Ctrl+C or the end of the duration.
fn run_online(model: &OrderBookModel, address: &str, options: &Options) -> Result<()> {
    let endpoint = DXEndpoint::create_with_role(Role::Feed)?;

    // The listener runs on the thread of the model, so it reads the book there, from the lists taken before.
    let (filter, depth) = (options.filter, options.depth);
    let buy = model.get_buy_orders()?;
    let sell = model.get_sell_orders()?;
    model.add_listener(move || {
        if let (Ok(buy), Ok(sell)) = (buy.to_vec(), sell.to_vec()) {
            print_book(filter, &buy, &sell, depth);
        }
    })?;
    model.attach(&endpoint.get_feed())?;
    endpoint.connect(address)?;
    if options.duration > 0 {
        std::thread::sleep(Duration::from_secs(options.duration));
    } else {
        // Ctrl+C ends the process.
        loop {
            std::thread::park();
        }
    }
    endpoint.close()?;
    Ok(())
}

/// Publishes individual orders on both sides and a composite buy order to a local hub, then prints the book with the
/// filter COMPOSITE and with the filter of the arguments.
fn run_offline(model: &OrderBookModel, options: &Options) -> Result<()> {
    let hub = DXEndpoint::create_with_role(Role::LocalHub)?;
    let publisher = hub.get_publisher();
    model.set_filter(OrderBookModelFilter::Composite)?;
    model.attach(&hub.get_feed())?;
    let symbol = options.symbol.as_str();
    let orders: Vec<Event> = vec![
        new_order(symbol, OrderSource::NTV, Scope::Order, Side::Buy, 1, 100.0, 10.0)?.into(),
        new_order(symbol, OrderSource::NTV, Scope::Order, Side::Buy, 2, 101.0, 5.0)?.into(),
        new_order(symbol, OrderSource::NTV, Scope::Order, Side::Sell, 3, 102.0, 7.0)?.into(),
        new_order(symbol, OrderSource::DEFAULT, Scope::Composite, Side::Buy, 4, 99.0, 2.0)?.into(),
    ];
    publish_until_not_empty(model, &publisher, &orders)?;
    print_model(model, options.depth)?;

    // The model keeps the orders of all scopes: the filter only chooses the ones it shows.
    model.set_filter(options.filter)?;
    print_model(model, options.depth)?;
    hub.close()?;
    Ok(())
}

/// Publishes the orders until the book has an order, then once more: the orders published before the subscription
/// of the model reaches the hub are lost, and the book shows only the orders that the filter chooses.
fn publish_until_not_empty(model: &OrderBookModel, publisher: &DXPublisher, orders: &[Event]) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        publisher.publish_events(orders)?;
        std::thread::sleep(Duration::from_millis(50));
        if !model.get_buy_orders()?.to_vec()?.is_empty() || !model.get_sell_orders()?.to_vec()?.is_empty() {
            // The model ignores the orders it already has, and gets the ones of a later subscription.
            publisher.publish_events(orders)?;
            std::thread::sleep(Duration::from_millis(50));
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err("the orders did not arrive".into());
        }
    }
}

fn new_order(
    symbol: &str,
    source: OrderSource,
    scope: Scope,
    side: Side,
    index: i64,
    price: f64,
    size: f64,
) -> Result<Order> {
    let mut order = Order::new(symbol);
    // The index holds the source in its high bits: set the source after it.
    order.index = index;
    order.set_source(source)?;
    order.set_scope(scope);
    order.set_order_side(side);
    order.price = price;
    order.size = size;
    Ok(order)
}

fn print_model(model: &OrderBookModel, depth: usize) -> Result<()> {
    let buy = model.get_buy_orders()?.to_vec()?;
    let sell = model.get_sell_orders()?.to_vec()?;
    print_book(model.get_filter()?, &buy, &sell, depth);
    Ok(())
}

fn print_book(filter: OrderBookModelFilter, buy: &[Order], sell: &[Order], depth: usize) {
    println!("Filter {filter}: {} buy, {} sell", buy.len(), sell.len());
    print_side("Buy", buy, depth);
    print_side("Sell", sell, depth);
}

fn print_side(name: &str, orders: &[Order], depth: usize) {
    for order in orders.iter().take(depth) {
        println!(
            "  {name} {} x {} ({}, {})",
            order.price,
            order.size,
            order.scope(),
            order.source().get_name()
        );
    }
}
