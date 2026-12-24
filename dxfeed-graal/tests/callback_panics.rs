//! A panic of a user listener stays inside the callback of the SDK: the process lives, `ErrorManager` has the report,
//! and the listener gets the later calls. One test per kind of callback that no other file checks; over `LOCAL_HUB`
//! endpoints and local files, no network needed.

mod support;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use dxfeed_graal::event::{EventFlags, Order, OrderSource, Quote, Scope, Side};
use dxfeed_graal::ipf::InstrumentProfile;
use dxfeed_graal::ipf::live::{ConnectionState, InstrumentProfileCollector, InstrumentProfileConnection};
use dxfeed_graal::model::{IndexedEventTxModel, IndexedTxModel, MarketDepthModel, OrderBookModel};
use dxfeed_graal::{ErrorManager, ObservableSubscriptionChangeListener, Symbol, TimePeriod};
use support::Hub;

const LONG: Duration = Duration::from_secs(10);

/// Counts the calls of a listener, and panics in the first one.
struct PanicFirst {
    message: &'static str,
    calls: usize,
    sender: Sender<usize>,
}

impl PanicFirst {
    fn new(message: &'static str) -> (Self, Calls) {
        let (sender, receiver) = mpsc::channel();
        let calls = 0;
        (PanicFirst { message, calls, sender }, Calls { message, receiver })
    }

    fn call(&mut self) {
        self.calls += 1;
        let _ = self.sender.send(self.calls);
        assert!(self.calls > 1, "{}", self.message);
    }
}

/// The calls that a [`PanicFirst`] counted.
struct Calls {
    message: &'static str,
    receiver: Receiver<usize>,
}

impl Calls {
    /// Waits for the call with the number `n`.
    fn wait_for(&self, n: usize) {
        while self.receiver.recv_timeout(LONG).expect("no call of the listener") < n {}
    }

    /// Waits for the first call and for the report of its panic by `component`.
    fn wait_for_the_panic(&self, component: &str) {
        self.wait_for(1);
        // The report comes right after the call, maybe on another thread.
        let deadline = Instant::now() + LONG;
        while !ErrorManager::get_errors()
            .iter()
            .any(|error| error.component == component && error.message.ends_with(self.message))
        {
            assert!(Instant::now() < deadline, "no report: {:?}", ErrorManager::get_errors());
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn order(index: i64, price: f64, flags: EventFlags) -> Order {
    let mut order = Order::new("PANIC");
    order.index = index;
    order.price = price;
    order.size = 1.0;
    order.event_flags = flags;
    order.set_source(OrderSource::NTV).unwrap();
    order.set_scope(Scope::Order);
    order.set_order_side(Side::Buy);
    order
}

/// Publishes a snapshot of one order, the first call of a transactional listener.
fn publish_snapshot(hub: &Hub) {
    let flags = EventFlags::SNAPSHOT_BEGIN | EventFlags::SNAPSHOT_END;
    hub.publish_and_process(&[order(0, 100.0, flags).into()]);
}

/// Publishes a transaction of one order, the second call.
fn publish_update(hub: &Hub) {
    hub.publish_and_process(&[order(1, 101.0, EventFlags::empty()).into()]);
}

#[test]
fn a_transactional_model_listener() {
    let hub = Hub::new();
    let (mut listener, calls) = PanicFirst::new("test panic in a tx listener");
    let _model = IndexedTxModel::<Order>::new_builder()
        .with_feed(&hub.feed)
        .with_symbol("PANIC")
        .with_sources([OrderSource::NTV])
        .with_listener(move |_, _, _| listener.call())
        .build()
        .unwrap();
    hub.executor.process_all_pending().unwrap();
    publish_snapshot(&hub);
    calls.wait_for_the_panic("TxModel");
    publish_update(&hub);
    calls.wait_for(2);
}

#[test]
fn an_indexed_event_transactional_model_listener() {
    let hub = Hub::new();
    let (mut listener, calls) = PanicFirst::new("test panic in an event tx listener");
    let _model = IndexedEventTxModel::<Order>::new_builder()
        .with_feed(&hub.feed)
        .with_symbol("PANIC")
        .with_source(OrderSource::NTV)
        .with_listener(move |_, _| listener.call())
        .build()
        .unwrap();
    hub.executor.process_all_pending().unwrap();
    publish_snapshot(&hub);
    calls.wait_for_the_panic("IndexedEventTxModel");
    publish_update(&hub);
    calls.wait_for(2);
}

#[test]
fn a_market_depth_model_listener() {
    let hub = Hub::new();
    let (mut listener, calls) = PanicFirst::new("test panic in a market depth listener");
    let _model = MarketDepthModel::<Order>::new_builder()
        .with_feed(&hub.feed)
        .with_symbol("PANIC")
        .with_sources([OrderSource::NTV])
        .with_listener(move |_, _| listener.call())
        .build()
        .unwrap();
    hub.executor.process_all_pending().unwrap();
    publish_snapshot(&hub);
    calls.wait_for_the_panic("MarketDepthModel");
    publish_update(&hub);
    calls.wait_for(2);
}

#[test]
fn an_order_book_listener_and_a_list_listener() {
    let hub = Hub::new();
    let model = OrderBookModel::new().unwrap();
    model.set_symbol(Some("PANIC")).unwrap();
    let (mut listener, book_calls) = PanicFirst::new("test panic in an order book listener");
    model.add_listener(move || listener.call()).unwrap();
    let buys = model.get_buy_orders().unwrap();
    let (mut listener, list_calls) = PanicFirst::new("test panic in a list listener");
    buys.add_listener(move |_| listener.call()).unwrap();
    model.attach(&hub.feed).unwrap();
    hub.executor.process_all_pending().unwrap();
    publish_snapshot(&hub);
    book_calls.wait_for_the_panic("OrderBookModel");
    list_calls.wait_for_the_panic("ObservableListModel");
    publish_update(&hub);
    book_calls.wait_for(2);
    list_calls.wait_for(2);
    assert_eq!(buys.to_vec().unwrap().len(), 2, "the model has both orders");
}

/// A change listener whose every method panics in its first call.
struct PanickingChanges {
    added: PanicFirst,
    removed: PanicFirst,
    closed: PanicFirst,
    configured: PanicFirst,
}

impl ObservableSubscriptionChangeListener for PanickingChanges {
    fn symbols_added(&mut self, _symbols: &[Symbol]) {
        self.added.call();
    }

    fn symbols_removed(&mut self, _symbols: &[Symbol]) {
        self.removed.call();
    }

    fn subscription_closed(&mut self) {
        self.closed.call();
    }

    fn configuration_changed(&mut self) {
        self.configured.call();
    }
}

#[test]
fn every_method_of_a_subscription_change_listener() {
    const COMPONENT: &str = "ObservableSubscription";
    let hub = Hub::new();
    let (added, added_calls) = PanicFirst::new("test panic in symbols_added");
    let (removed, removed_calls) = PanicFirst::new("test panic in symbols_removed");
    let (closed, closed_calls) = PanicFirst::new("test panic in subscription_closed");
    let (configured, configured_calls) = PanicFirst::new("test panic in configuration_changed");
    let subscription = hub.feed.create_subscription::<Quote>().unwrap();
    subscription
        .add_change_listener(PanickingChanges {
            added,
            removed,
            closed,
            configured,
        })
        .unwrap();

    subscription.add_symbols(["A", "B"]).unwrap();
    added_calls.wait_for_the_panic(COMPONENT);
    subscription.add_symbols(["C"]).unwrap();
    added_calls.wait_for(2);

    subscription.remove_symbols(["A"]).unwrap();
    removed_calls.wait_for_the_panic(COMPONENT);
    subscription.remove_symbols(["B"]).unwrap();
    removed_calls.wait_for(2);

    let period = |text: &str| Some(TimePeriod::value_of(text).unwrap());
    subscription.set_aggregation_period(period("1s")).unwrap();
    configured_calls.wait_for_the_panic(COMPONENT);
    subscription.set_aggregation_period(period("2s")).unwrap();
    configured_calls.wait_for(2);

    subscription.close().unwrap();
    closed_calls.wait_for_the_panic(COMPONENT);
    assert!(subscription.is_closed().unwrap());
}

#[test]
fn an_instrument_profile_update_listener() {
    let collector = InstrumentProfileCollector::new().unwrap();
    let (mut listener, calls) = PanicFirst::new("test panic in an update listener");
    collector.add_update_listener(move |_| listener.call()).unwrap();
    let mut profile = InstrumentProfile::new();
    profile.instrument_type = "STOCK".into();
    profile.symbol = "PANIC".into();
    collector.update_instrument_profile(&profile).unwrap();
    calls.wait_for_the_panic("InstrumentProfileCollector");
    profile.description = "Updated".into();
    collector.update_instrument_profile(&profile).unwrap();
    calls.wait_for(2);
}

#[test]
fn an_instrument_profile_connection_listener() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/profiles.ipf");
    let collector = InstrumentProfileCollector::new().unwrap();
    let connection = InstrumentProfileConnection::create_connection(file.to_str().unwrap(), &collector).unwrap();
    let (mut listener, calls) = PanicFirst::new("test panic in an ipf state listener");
    let (sender, states) = mpsc::channel();
    connection
        .add_state_change_listener(move |_, state| {
            let _ = sender.send(state);
            listener.call();
        })
        .unwrap();
    connection.start().unwrap();
    calls.wait_for_the_panic("InstrumentProfileConnection");
    // The connection completes, and tells the listener so.
    while states.recv_timeout(LONG).unwrap() != ConnectionState::Completed {}
    connection.close().unwrap();
}

#[cfg(feature = "experimental")]
#[test]
fn an_event_peek_of_a_time_series_model() {
    use dxfeed_graal::event::TimeAndSale;
    use dxfeed_graal::model::TimeSeriesTxModel;

    let hub = Hub::new();
    let (mut peek, peeks) = PanicFirst::new("test panic in an event peek");
    let (sender, snapshots) = mpsc::channel();
    let _model = TimeSeriesTxModel::<TimeAndSale>::new_builder()
        .with_feed(&hub.feed)
        .with_symbol("PANIC")
        .with_from_time(1_000)
        .with_event_peek(move |_| peek.call())
        .with_listener(move |_, sales, _| {
            let _ = sender.send(sales.count());
        })
        .build()
        .unwrap();
    hub.executor.process_all_pending().unwrap();
    let sale = |time: i64, flags: EventFlags| {
        let mut sale = TimeAndSale::new("PANIC");
        sale.price = 10.0;
        sale.size = 1.0;
        sale.event_flags = flags;
        sale.set_time(time);
        sale.into()
    };
    hub.publish_and_process(&[
        sale(2_000, EventFlags::SNAPSHOT_BEGIN),
        sale(1_000, EventFlags::SNAPSHOT_END),
    ]);
    peeks.wait_for_the_panic("TimeSeriesTxModel");
    peeks.wait_for(2);
    assert_eq!(snapshots.recv_timeout(LONG).unwrap(), 2, "the listener got both sales");
}
