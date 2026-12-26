//! Instrument profiles (`com.dxfeed.ipf`): the reference data of instruments in the Instrument Profile Format, read
//! from files and URLs, written to files and memory, followed live with [`live`], arranged into option chains with
//! [`option`] and used as a filter of symbols with [`IpfSymbolFilter`].
//!
//! An [`InstrumentProfile`] is a Rust copy of a profile; an [`InstrumentProfileHandle`] keeps it in the SDK, which
//! saves the copies when large files are read, filtered, written or looked up in schedules.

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
