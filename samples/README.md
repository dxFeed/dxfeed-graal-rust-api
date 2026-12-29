# Samples

The samples follow the samples of the dxFeed Java API and have the names and groups of the samples of the C++ API.
[Samples](../README.md#samples) in the README of the repository tells how to run them.
The commands below start in the root of the repository.

- [API](#api)
- [Candle](#candle)
- [Console](#console)
- [File](#file)
- [IPF](#ipf)
- [Model](#model)
- [Schedule](#schedule)
- [OnDemand](#ondemand)
- [ORCS](#orcs)
- [UI](#ui)

## API

- [x] [AuthSample](API/AuthSample/main.rs)
  demonstrates how to connect to an endpoint that requires an authentication token, subscribe to market data events,
  and handle periodic token updates
- [x] [ConnectSample](API/ConnectSample/main.rs)
  demonstrates how to connect to the endpoint and subscribe to various market events
- [x] [DXFeedFilterSample](API/DXFeedFilterSample/main.rs)
  demonstrates how a feed filter accepts subscriptions and events by symbol patterns, classifies them into named
  categories and backs the updates of dynamic filters with its tracker; it needs no connection (cargo feature
  `experimental`: `cargo run --features experimental --bin DXFeedFilterSample`)
- [x] [LoginHandlerSample](API/LoginHandlerSample/main.rs)
  demonstrates how a login handler gives a connection an auth token whenever the server asks for one, and how to
  renew the token without a restart; without arguments it starts a local publisher that requires a login, so it runs
  offline
- [x] [PrintQuoteEventsSample](API/PrintQuoteEventsSample/main.rs)
  is a simple demonstration of how to subscribe to the `Quote` event, using the `DXFeed` instance singleton and the
  `dxfeed.system.properties` file
- [x] [PublishProfilesSample](API/PublishProfilesSample/main.rs)
  is a simple demonstration of how to publish market events
- [x] [RequestProfileSample](API/RequestProfileSample/main.rs)
  using an address like `localhost:7700` and a symbol like `A:TEST`, connects to the running `PublishProfilesSample`
  sample, prints the profile of the symbol and exits
- [x] [QuoteAndTradeSample](API/QuoteAndTradeSample/main.rs)
  demonstrates how to create multiple event listeners and subscribe to `Quote` and `Trade` events
- [x] [ReconnectSample](API/ReconnectSample/main.rs)
  demonstrates how to connect to an endpoint, subscribe to market data events, and handle reconnections and
  re-subscribing

## Candle

- [x] [CandleSample](Candle/CandleSample/main.rs)
  demonstrates how to subscribe to `Candle` events from a time with the candle symbol attributes
- [x] [CandleDataSample](Candle/CandleDataSample/main.rs)
  demonstrates how to query the CandleData service using the `HistoryEndpoint`
- [x] [FetchDailyCandlesSample](Candle/FetchDailyCandlesSample/main.rs)
  demonstrates how to fetch the candles of the last N days for a symbol

## Console

The terminal variants of the [UI](#ui) samples run in any terminal and build with the cargo feature `tui`. They take
the whole screen, show the last message of the log of the SDK on their bottom line and quit on `q` or Esc:

```bash
cd samples/Console/TimeAndSalesConsoleSample
cargo run --features tui --bin TimeAndSalesConsoleSample -- AAPL
```

- [x] [CandleChartConsoleSample](Console/CandleChartConsoleSample/main.rs)
  draws the newest candles of a candle symbol from a from-time as a candlestick chart in the terminal with
  `TimeSeriesTxModel`
- [x] [LastEventConsoleSample](Console/LastEventConsoleSample/main.rs)
  demonstrates how to subscribe to various market events with the dxFeed API, cache them in memory, and take
  snapshots of these events based on user input
- [x] [TimeAndSalesConsoleSample](Console/TimeAndSalesConsoleSample/main.rs)
  shows the last trades of a symbol in a table in the terminal with `IndexedTxModel` and the description of the
  instrument from `Profile`

## File

- [x] [ConvertTapeFileSample](File/ConvertTapeFileSample/main.rs)
  demonstrates how to convert one tape file to another tape file with optional intermediate processing or filtering
- [x] [FileParserSample](File/FileParserSample/main.rs)
  demonstrates how to read events from a tape file
- [x] [WriteTapeFileSample](File/WriteTapeFileSample/main.rs)
  demonstrates how to write events to a tape file
- [x] [TapeWriterSample](File/TapeWriterSample/main.rs)
  demonstrates how to write QD records to a tape file with the QTP writer of the SDK, without an endpoint (cargo
  feature `experimental`: `cargo run --features experimental --bin TapeWriterSample`)

## IPF

- [x] [IpfSample](IPF/IpfSample/main.rs)
  is a simple demonstration of how to get instrument profiles
- [x] [IpfSymbolFilterSample](IPF/IpfSymbolFilterSample/main.rs)
  demonstrates how to use the symbols of an instrument profile source as a filter
- [x] [IpfLiveSample](IPF/IpfLiveSample/main.rs)
  is a simple demonstration of how to get live updates of instrument profiles
- [x] [IpfWriteSample](IPF/IpfWriteSample/main.rs)
  demonstrates how to write instrument profiles to a file (zip, gzip or plain text by its name) and read them back
- [x] [OptionChainSample](IPF/OptionChainSample/main.rs)
  demonstrates how to build option chains, and prints quotes for nearby option strikes

## Model

- [x] [SimpleOrderBookSample](Model/SimpleOrderBookSample/main.rs)
  demonstrates how to build an order book of a symbol and an order source with `IndexedEventTxModel`
- [x] [IncOrderSnapshotSample](Model/IncOrderSnapshotSample/main.rs)
  demonstrates how to subscribe to the `Order` event and handle snapshots and updates
- [x] [MultipleMarketDepthSample](Model/MultipleMarketDepthSample/main.rs)
  demonstrates how to use the `MarketDepthModel` to manage and display order books for multiple symbols
- [x] [PriceLevelBookSample](Model/PriceLevelBookSample/main.rs)
  demonstrates how to compile a price level book (market by price) that aggregates individual orders (market by
  order)
- [x] [MarketDepthModelSample](Model/MarketDepthModelSample/main.rs)
  demonstrates how to use the `MarketDepthModel`
- [x] [OrderBookModelSample](Model/OrderBookModelSample/main.rs)
  demonstrates how to use the `OrderBookModel` to build an order book and choose its orders with a filter

## Schedule

- [x] [ScheduleSample](Schedule/ScheduleSample/main.rs)
  demonstrates how to get various scheduling information for instruments

## OnDemand

- [x] [OnDemandSample](OnDemand/OnDemandSample/main.rs)
  demonstrates how to use the dxFeed on-demand history data replay service API

## ORCS

- [x] [PriceLevelServiceClientSample](Orcs/PriceLevelServiceClientSample/main.rs)
  demonstrates how to get the price levels and the quotes of a symbol for a period from the Order Reconstruction
  Service (ORCS) with `PriceLevelService`

## UI

The window samples need a display with OpenGL 2 or later (X11 or Wayland on Linux) and one of the system fonts they
look for (Segoe UI or Arial on Windows, Helvetica, SF or Arial on macOS, DejaVu Sans, Liberation Sans or Noto Sans on
Linux): they embed none. They build with the cargo feature `gui`, so the samples without it pull no window toolkit:

```bash
cd samples/UI/DXFeedTimeAndSalesSample
cargo run --features gui --bin DXFeedTimeAndSalesSample
```

- [x] [DXFeedCandleChartSample](UI/DXFeedCandleChartSample/main.rs)
  draws the candles of a candle symbol from a from-time as a candlestick chart with `TimeSeriesTxModel`
- [x] [DXFeedMarketDepthSample](UI/DXFeedMarketDepthSample/main.rs)
  shows the bid and ask orders of a symbol with `OrderBookModel`, its filter and lot size, and the description of the
  instrument from `Profile`
- [x] [DXFeedPriceLevelBookSample](UI/DXFeedPriceLevelBookSample/main.rs)
  shows the price levels of a symbol that the `PriceLevelBook` of `PriceLevelBookSample` sums up from the orders of a
  market-by-order source, with the depth and the aggregation period changed in the running book
- [x] [DXFeedTimeAndSalesSample](UI/DXFeedTimeAndSalesSample/main.rs)
  shows the last trades of a symbol with `IndexedTxModel` and the description of the instrument from `Profile`
