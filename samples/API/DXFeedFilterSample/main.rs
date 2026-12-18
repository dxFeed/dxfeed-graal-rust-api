//! Usage: `cargo run --features experimental --bin DXFeedFilterSample`
//!
//! Demonstrates the feed filters for the classification and the pre-validation of subscriptions: a filter that
//! accepts or rejects subscriptions by a symbol pattern, a filter as a classifier into named categories, and the
//! tracker that backs the updates of dynamic filters. Needs no connection.

use dxfeed_graal::event::{EventType, Quote, Trade};
use dxfeed_graal::feed_filter::DXFeedFilter;
use dxfeed_graal::{DXEndpoint, Role};

fn main() -> dxfeed_graal::Result<()> {
    let endpoint = DXEndpoint::create_with_role(Role::LocalHub)?;

    demonstrate_filter(&endpoint)?;
    demonstrate_classifier(&endpoint)?;
    demonstrate_tracker(&endpoint)?;

    endpoint.close()
}

fn demonstrate_filter(endpoint: &DXEndpoint) -> dxfeed_graal::Result<()> {
    println!("=== DXFeedFilter Demo ===");

    let filter = DXFeedFilter::new_builder(endpoint)
        .with_category("a-symbols", "A*")
        .build()?;

    // Test subscription acceptance.
    println!("AAPL accepted: {}", filter.accept(EventType::Trade, "AAPL")?); // true
    println!("AMZN accepted: {}", filter.accept(EventType::Quote, "AMZN")?); // true
    println!("GOOG accepted: {}", filter.accept(EventType::Trade, "GOOG")?); // false

    // Test event acceptance.
    println!(
        "Trade(AAPL) accepted: {}",
        filter.accept_event(&Trade::new("AAPL").into())?
    ); // true
    println!(
        "Trade(GOOG) accepted: {}",
        filter.accept_event(&Trade::new("GOOG").into())?
    ); // false

    // Classify with a named category.
    println!(
        "AAPL classify: {}",
        category(filter.get_category(EventType::Trade, "AAPL")?)
    ); // a-symbols
    println!(
        "GOOG classify: {}",
        category(filter.get_category(EventType::Trade, "GOOG")?)
    ); // null
    println!();

    Ok(())
}

fn demonstrate_classifier(endpoint: &DXEndpoint) -> dxfeed_graal::Result<()> {
    println!("=== DXFeedFilter Classifier Demo ===");

    let classifier = DXFeedFilter::new_builder(endpoint)
        .with_category("tech-A", "A*")
        .with_category("tech-G", "G*")
        .with_category("other", "*")
        .build()?;

    // Classify subscriptions.
    println!(
        "AAPL -> {}",
        category(classifier.get_category(EventType::Quote, "AAPL")?)
    ); // tech-A
    println!(
        "GOOG -> {}",
        category(classifier.get_category(EventType::Quote, "GOOG")?)
    ); // tech-G
    println!(
        "MSFT -> {}",
        category(classifier.get_category(EventType::Quote, "MSFT")?)
    ); // other

    // Classify events.
    println!(
        "Trade(AMZN) -> {}",
        category(classifier.get_event_category(&Trade::new("AMZN").into())?)
    ); // tech-A
    println!(
        "Trade(IBM) -> {}",
        category(classifier.get_event_category(&Trade::new("IBM").into())?)
    ); // other

    // Accept checks against any category.
    println!("AAPL accepted: {}", classifier.accept(EventType::Quote, "AAPL")?); // true
    println!(
        "Quote(MSFT) accepted: {}",
        classifier.accept_event(&Quote::new("MSFT").into())?
    ); // true
    println!();

    Ok(())
}

fn demonstrate_tracker(endpoint: &DXEndpoint) -> dxfeed_graal::Result<()> {
    println!("=== DXFeedFilter Tracker Demo ===");

    let filter = DXFeedFilter::new_builder(endpoint)
        .with_category("a-symbols", "A*")
        .build()?;
    let tracker = filter.get_tracker()?;

    // A filter of plain symbol patterns does not change; an ipf[...] expression with an update period does.
    println!("is_dynamic(): {}", filter.is_dynamic()?); // false

    // Initially the tracker returns the filter that was just built: the text of a filter identifies its version.
    println!(
        "get_current_filter() is the filter: {}",
        tracker.get_current_filter()?.to_string() == filter.to_string()
    ); // true

    // For a static filter the listener never fires; see IpfLiveSample for dynamic data.
    // NOTE: Always consult get_current_filter after adding a listener (an update that happened before adding the
    // listener can be missed). Updating a current filter voluntarily and from a listener should always be
    // synchronized to avoid racy updates.
    let listener = tracker.add_listener(|| println!("  filter updated"))?;
    tracker.remove_listener(listener)?;
    println!("listener add/remove completed on static filter");
    println!();

    Ok(())
}

/// The category as Java prints it: `null` for none.
fn category(category: Option<String>) -> String {
    category.unwrap_or_else(|| "null".to_owned())
}
