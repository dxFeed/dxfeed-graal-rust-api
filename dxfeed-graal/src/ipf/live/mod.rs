//! Live instrument profiles (`com.dxfeed.ipf.live`): a collector of profiles and a connection that fills it from a
//! file or a service and keeps it up to date.

mod collector;
mod connection;

pub(crate) use collector::UpdateIterator;
pub use collector::{CollectedInstrumentProfile, Generation, InstrumentProfileCollector};
pub use connection::{ConnectionState, InstrumentProfileConnection};
