# Supported Features

What dxFeed Graal Rust API covers of the dxFeed Java API and what it adds.
[Current State](../README.md#current-state) in the README of the repository names the Java members that are left out.

- [Endpoint Roles](#endpoint-roles)
- [Event Types](#event-types)
- [Subscription Symbols](#subscription-symbols)
- [Subscriptions & Models](#subscriptions--models)
- [IPF & Schedule](#ipf--schedule)
- [Services](#services)
- [Other Features](#other-features)

## Endpoint Roles

- [x] [FEED](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#FEED) (`Role::Feed`) connects to
  the remote data feed provider and is optimized for real-time or delayed data processing, this is a default role
- [x] [STREAM_FEED](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#STREAM_FEED)
  (`Role::StreamFeed`) is similar to FEED and also connects to the remote data feed provider but is designed for bulk
  data parsing from files
- [x] [PUBLISHER](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#PUBLISHER)
  (`Role::Publisher`) connects to the remote publisher hub (also known as multiplexor) or creates a publisher on the
  local host ([WriteTapeFileSample](../samples/File/WriteTapeFileSample/main.rs))
- [x] [STREAM_PUBLISHER](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#STREAM_PUBLISHER)
  (`Role::StreamPublisher`) is similar to PUBLISHER and also connects to the remote publisher hub, but is designed for
  bulk data publishing
- [x] [LOCAL_HUB](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#LOCAL_HUB)
  (`Role::LocalHub`) is a local hub without the ability to establish network connections. Events published via
  publisher are delivered to local feed only
- [x] [ON_DEMAND_FEED](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXEndpoint.Role.html#ON_DEMAND_FEED)
  (`Role::OnDemandFeed`) is similar to FEED, but it is designed to be used with `OnDemandService` for historical data
  replay only

## Event Types

- [x] [Order](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Order.html) is a snapshot of the full
  available market depth for a symbol
- [x] [SpreadOrder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/SpreadOrder.html) is a snapshot of the
  full available market depth for all spreads
- [x] [AnalyticOrder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/AnalyticOrder.html) represents an
  extension of Order introducing analytic information, e.g., adding iceberg-related information to this order
- [x] [OrderBase](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/OrderBase.html) holds the common fields
  of the order events; it is received only, as Java refuses to publish it
- [x] [Trade](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Trade.html) is a snapshot of the price and
  size of the last trade during regular trading hours and an overall day volume and day turnover
- [x] [TradeETH](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/TradeETH.html) is a snapshot of the price
  and size of the last trade during extended trading hours and the extended trading hours day volume and day turnover
- [x] [Candle](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/candle/Candle.html) - event with open, high, low,
  and close prices and other information for a specific period
- [x] [DailyCandle](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/candle/DailyCandle.html) (deprecated in Java)
  is the former daily candle with additional properties, which have moved to `Candle`
- [x] [Quote](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Quote.html) is a snapshot of the best bid and
  ask prices and other fields that change with each quote
- [x] [Profile](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Profile.html) is a snapshot that contains
  the security instrument description
- [x] [Summary](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/Summary.html) is a snapshot of the trading
  session, including session highs, lows, etc.
- [x] [TimeAndSale](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/TimeAndSale.html) - represents a trade
  or other market event with price, like market open/close price, etc.
- [x] [Greeks](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/option/Greeks.html) is a snapshot of the option
  price, Black-Scholes volatility, and Greeks
- [x] [Series](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/option/Series.html) is a snapshot of computed
  values available for all options series for a given underlying symbol based on options market prices
- [x] [TheoPrice](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/option/TheoPrice.html) is a snapshot of the
  theoretical option price computation that is periodically performed
  by [dxPrice](http://www.devexperts.com/en/products/price.html) model-free computation
- [x] [Underlying](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/option/Underlying.html) is a snapshot of
  computed values available for an option underlying symbol based on the market’s option prices
- [x] [Message](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/misc/Message.html) is an event with an
  application-specific attachment
- [x] [TextMessage](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/misc/TextMessage.html) is a message event
  with a text payload
- [x] [Configuration](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/misc/Configuration.html) is a configuration
  event with an application-specific attachment and a version
- [x] [TextConfiguration](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/misc/TextConfiguration.html) is a
  configuration event with a text payload and a version
- [x] [OptionSale](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/OptionSale.html) is an event that
  represents a trade or another market event with the price (for example, market open/close price, etc.) for each
  option symbol listed under the specified Underlying
- [x] [OtcMarketsOrder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/OtcMarketsOrder.html) represents
  an extension of `Order` for the symbols traded on the OTC Markets
- [x] [OrderImbalance](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/OrderImbalance.html) shows the
  imbalance between buy and sell orders during auctions
- [x] [NuamOrder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/custom/NuamOrder.html) is an extension of
  `Order` for the NUAM exchange
- [x] [NuamTrade](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/custom/NuamTrade.html) is an extension of
  `Trade` for the NUAM exchange
- [x] [NuamTimeAndSale](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/custom/NuamTimeAndSale.html) is an
  extension of `TimeAndSale` for the NUAM exchange
- [x] [MarketMaker](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/market/MarketMaker.html) is the bid and ask of
  a market maker on an exchange

All of them print in the format of Java's `toString`, and each has the event symbol and the event time, owned
(`Event`) or borrowed (`EventRef` and the views). `EventType::get_name`, `FromStr` and `EventType::ALL` name and list
the types.

## Subscription Symbols

- [x] String is a string representation of the symbol (`Symbol::String`)
- [x] [TimeSeriesSubscriptionSymbol](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/osub/TimeSeriesSubscriptionSymbol.html)
  represents subscription to time-series events (`Symbol::time_series`)
- [x] [IndexedEventSubscriptionSymbol](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/osub/IndexedEventSubscriptionSymbol.html)
  represents subscription to a specific source of indexed events (`Symbol::indexed`), with the order sources
- [x] [WildcardSymbol.ALL](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/osub/WildcardSymbol.html#ALL) represents
  a *wildcard* subscription to all events of the specific event type (`Symbol::Wildcard`)
- [x] [CandleSymbol](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/event/candle/CandleSymbol.html) symbol used with
  `DXFeedSubscription` to subscribe for `Candle` events, with all its attributes, `CandlePeriod` parsing and
  `MarketEventSymbols`

## Subscriptions & Models

- [x] [DXFeedSubscription](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXFeedSubscription.html) is a
  subscription for a set of symbols and event types: typed and untyped, with listeners, change listeners (with
  `configuration_changed`), the symbols
  (`set_symbols`, `get_symbols`, `get_decorated_symbols`, `clear`), the aggregation period, the events batch limit,
  dropped events, executors, and standalone subscriptions attached to feeds; `DXFeedTimeSeriesSubscription` for time
  series
- [x] [DXPublisher](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXPublisher.html) publishes events, and its
  observable subscription tells which symbols are subscribed
- [x] [GetLastEvent](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXFeed.html#getLastEvent-E-)
  returns the last event for the specified event instance; also `get_last_event_if_subscribed`, `get_last_events`,
  `get_last_event_promise` and `get_last_events_promises`
- [x] [GetTimeSeriesPromise](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/api/DXFeed.html#getTimeSeriesPromise-java.lang.Class-java.lang.Object-long-long-)
  requests time series events for the specified event type, symbol, and time range; also
  `get_indexed_events_promise`
- [x] [Promise](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/promise/Promise.html) with `when_done`,
  `when_done_async` and `complete`, `Promises::all_of` and `Promises::any_of`; promises created in Rust with
  `Promise::new`, `Promise::completed` and `Promise::failed`, failed with `complete_exceptionally` and a
  `JavaExceptionClass`
- [x] Async: `Promise` and `AnyOf` are awaited with `.await` on any executor (`IntoFuture`), with `cancel()` on the
  future and `Error::ShutDown` on `system::shutdown()`; the blocking network requests of the history service, the price
  level service and the instrument profile reader have `_async` variants (`RequestFuture`); subscriptions turn into
  streams of owned events (`EventStream`, `futures_core::Stream` with the feature `stream`) with a bounded buffer that
  drops the oldest events, or over the event queue of the subscription, with the conflation of the SDK while the
  consumer lags; a `SharedEventQueue` turns into a stream of events with tags (`TaggedEventStream`); the transactional
  models, the market depth model and the order book model stream whole transactions and books (`ModelStream`)
- [x] Event queues: the events of subscriptions polled on a thread of the application (`EventQueue`), and a
  `SharedEventQueue` with tags whose executor runs the models, the collector and the promise handlers in the polls
- [x] Transactional models of indexed and time-series events: `IndexedTxModel`, `TimeSeriesTxModel`,
  `IndexedEventTxModel`
- [x] Market depth model of orders: `MarketDepthModel`
- [x] List models: `OrderBookModel`, `IndexedEventModel`, `TimeSeriesEventModel` and their `ObservableListModel`

## IPF & Schedule

- [x] [InstrumentProfile](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/InstrumentProfile.html) represents basic
  profile information about a market instrument, with typed fields
  ([IpfSample](../samples/IPF/IpfSample/main.rs))
- [x] [InstrumentProfileReader](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/InstrumentProfileReader.html) reads
  instrument profiles from files, URLs and bytes using Instrument Profile Format (IPF)
- [x] [InstrumentProfileWriter](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/InstrumentProfileWriter.html)
  writes instrument profiles to files and bytes
- [x] [InstrumentProfileConnection](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/live/InstrumentProfileConnection.html)
  connects to an instrument profile URL and reads instrument profiles with support of streaming live updates
- [x] [InstrumentProfileCollector](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/live/InstrumentProfileCollector.html)
  collects instrument profile updates and provides the live instrument profiles list, with generations
  ([IpfLiveSample](../samples/IPF/IpfLiveSample/main.rs))
- [x] `InstrumentProfileHandle` keeps a profile in the SDK as a Java object: the reader, the writer, the collector
  (updates, view and listeners) and the schedule lookups take and give handles next to Rust copies, so a large IPF
  file is read, filtered, written and looked up without copying every profile; reading and writing take a few times
  less time than with copies. The collector takes the handles it is given and gives read-only ones, so the profiles
  it stores cannot be modified
- [x] `IpfSymbolFilter` accepts the symbols of an instrument profile source, as the filter `ipf[<address>,update=1h]`
  of an address does ([IpfSymbolFilterSample](../samples/IPF/IpfSymbolFilterSample/main.rs))
- [x] [OptionChainsBuilder](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ipf/option/OptionChainsBuilder.html) builds
  option chains ([OptionChainSample](../samples/IPF/OptionChainSample/main.rs))
- [x] The glossary: `PriceIncrements`, `Cfi` and additional underlyings
- [x] [Schedule](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/schedule/Schedule.html) provides API to retrieve and
  explore various exchanges’ trading schedules and different financial instrument classes: days, sessions, holidays,
  venues, the schedule defaults, UTC and NYSE, the `accept` of the day and session filters, and custom filters with a
  Rust predicate
  ([ScheduleSample](../samples/Schedule/ScheduleSample/main.rs))

## Services

- [x] [OnDemandService](https://docs.dxfeed.com/dxfeed/api/com/dxfeed/ondemand/OnDemandService.html) provides on-demand
  historical tick data replay controls, with property change listeners
  ([OnDemandSample](../samples/OnDemand/OnDemandSample/main.rs))
- [x] `PriceLevelService` gets the price levels and the quotes of the Order Reconstruction Service (ORCS), with
  `PriceLevelChecker` and `AuthOrderSource`
  ([PriceLevelServiceClientSample](../samples/Orcs/PriceLevelServiceClientSample/main.rs))
- [x] `HistoryEndpoint` gets candles and time and sales from the history service
  ([CandleDataSample](../samples/Candle/CandleDataSample/main.rs))

## Other Features

- [x] System properties, the `dxfeed.system.properties` file and `DXFEED_*` environment variables, the default
  endpoint and feed (`get_instance`)
- [x] Endpoint properties, states and state listeners, `reconnect`, `disconnect_and_clear`, `await_processed`,
  `await_not_connected`, user and password, `AuthToken`, event types and aggregation period info
- [x] [Message connectors](../README.md#message-connectors) of an endpoint: their addresses, states, connections, statistics and
  control (start, stop, restart, reconnect, the reconnect delay)
- [x] `TimeFormat`, `TimePeriod`, `TimeZone`, the logging bridge (`logging`) and executors with thread pools
- [x] `close_and_await_termination`, explicit shutdown and clean process exit
- [x] Isolate arguments (heap size, GC options) and the runtime statistics of the isolate
- [x] Errors without a caller: `ErrorManager` with a handler and a journal
- [x] [Login handlers](../README.md#login-handlers) (`LoginHandler`): tokens of the connections renewed without a restart
- [x] Deployment of the SDK library next to executables, a download cache for the SDK archive
- [x] The [Tools](../README.md#tools) binary and the QDS tools of the SDK (`qds::Tools`): the symbol list parser and the
  qds-tools runner
- [x] With the cargo feature `experimental`: feed filters (`DXFeedFilter`, its builder and its tracker with
  listeners), the ready signal of the event queues (an `eventfd` or a Windows event), the event peek of
  `TimeSeriesTxModel`, the message connector listener, the last connection errors and the [QTP writer](../README.md#qtp-writer)
  (`qtp::QtpWriter`)
