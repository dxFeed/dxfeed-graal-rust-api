//! Instrument profiles (`com.dxfeed.ipf`): the reference data of instruments in the Instrument Profile Format, read
//! from files and URLs, written to files and memory, followed live with [`live`], arranged into option chains with
//! [`option`] and used as a filter of symbols with [`IpfSymbolFilter`].
//!
//! An [`InstrumentProfile`] is a Rust copy of a profile; an [`InstrumentProfileHandle`] keeps it in the SDK, which
//! saves the copies when large files are read, filtered, written or looked up in schedules.
//!
//! # Examples
//!
//! The stocks of a source, here the text of a file in memory; a file or a URL is read with
//! [`read_from_file`](InstrumentProfileReader::read_from_file):
//!
//! ```
//! use dxfeed_graal::ipf::InstrumentProfileReader;
//!
//! let text = concat!(
//!     "#STOCK::=TYPE,SYMBOL,DESCRIPTION,CURRENCY\n",
//!     "#ETF::=TYPE,SYMBOL,DESCRIPTION\n",
//!     "STOCK,AAPL,Apple Inc.,USD\n",
//!     "ETF,SPY,SPDR S&P 500 ETF\n",
//!     "##COMPLETE\n",
//! );
//! let reader = InstrumentProfileReader::new()?;
//! let profiles = reader.read_from_bytes(text.as_bytes(), "profiles.ipf")?;
//! assert_eq!(profiles.len(), 2);
//! assert!(reader.was_complete()?);
//! for stock in profiles.iter().filter(|profile| profile.instrument_type == "STOCK") {
//!     println!("{}: {}, {}", stock.symbol, stock.description, stock.currency);
//! }
//! # Ok::<(), dxfeed_graal::Error>(())
//! ```

pub mod live;
pub mod option;
pub(crate) mod profile;
pub(crate) mod profile_handle;
mod reader;
mod symbol_filter;
mod writer;

pub use profile::{InstrumentProfile, InstrumentProfileField, InstrumentProfileType};
pub use profile_handle::InstrumentProfileHandle;
pub use reader::InstrumentProfileReader;
pub use symbol_filter::IpfSymbolFilter;
pub use writer::InstrumentProfileWriter;
