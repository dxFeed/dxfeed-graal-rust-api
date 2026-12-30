//! A filter that accepts the symbols of an instrument profile source.

use std::fmt;

use dxfeed_graal_sys as sys;

use crate::error::{Result, c_string};
use crate::handle::Handle;
use crate::isolate::call;

/// A filter that accepts the symbols of an instrument profile source (`com.dxfeed.ipf.filter.IPFSymbolFilter` of QD).
///
/// It reads the source when it is created and again on an [`update`](Self::update). The calls that read it block the
/// calling thread and cannot be cancelled: QD waits up to 30 seconds for a connect and 60 seconds for each read, or
/// as long as the system properties `com.devexperts.io.URLInputStream.connectTimeout` and
/// `com.devexperts.io.URLInputStream.readTimeout` say. Set the properties before the first read of an address in the
/// process: a later change has no effect.
///
/// # Dynamic filters
///
/// A filter with the option `update` is dynamic. All the users of a dynamic filter with the same specification in the
/// process share it and see the updates of each other: the filters created here, the filters of addresses and of
/// feeds. The user and the password are not compared: a specification that differs only in them gives the filter that
/// is already there, read with the first ones.
///
/// It updates on its own only while a feed, an address or a listener of a feed filter uses it; otherwise it changes by
/// [`update`](Self::update) and [`force_update`](Self::force_update) only. A filter without `update` is a separate one
/// for each [`create`](Self::create).
///
/// ```no_run
/// use dxfeed_graal::ipf::IpfSymbolFilter;
///
/// # fn main() -> dxfeed_graal::Result<()> {
/// let filter = IpfSymbolFilter::create("ipf[https://example.com/profiles.ipf.gz,update=1h]")?;
/// println!("{} symbols", filter.get_number_of_symbols()?);
/// if filter.accept("AAPL")? {
///     println!("AAPL is one of them");
/// }
/// filter.update()?; // reads the source again if it has changed
/// # Ok(())
/// # }
/// ```
#[doc(alias = "IPFSymbolFilter")]
pub struct IpfSymbolFilter {
    handle: Handle<sys::dxfg_v4_ipf_symbol_filter_t>,
}

impl IpfSymbolFilter {
    /// Reads the source of the specification `spec` and creates a filter of its symbols (`create`), blocking the
    /// calling thread.
    ///
    /// `spec` is `ipf[<address>]` or `ipf[<address>,<option>,...]`, as in a filter of an address, or only the part in
    /// the brackets. The address is a URL, a file path or `<host>:<port>`. The options:
    ///
    /// - `update=<period>`, such as `update=1h`: the filter is [dynamic](Self#dynamic-filters);
    /// - `schedule=<trading hours>`, together with `update`: no update during the trading sessions; an empty value
    ///   takes the trading hours of the profiles;
    /// - `user=<name>` and `password=<password>`.
    ///
    /// In `ipf[...]` a backslash escapes the next character, so a Windows path needs `\\` or `/` there. Without
    /// `ipf[...]` a backslash is a part of the path, so an address with a comma or an unpaired bracket needs `ipf[...]`
    /// with these characters escaped.
    ///
    /// Returns [`Error::Java`](crate::Error::Java) if the source cannot be read or the specification is wrong; the
    /// next call reads the source again.
    pub fn create(spec: &str) -> Result<Self> {
        let spec = c_string(spec, "the filter specification")?;
        // SAFETY: the specification is NUL-terminated and the out-pointer is valid for writes.
        let handle = Handle::create(|t, out| unsafe { sys::dxfg_v4_IPFSymbolFilter_create(t, spec.as_ptr(), out) })?;
        Ok(IpfSymbolFilter { handle })
    }

    /// Whether the filter accepts `symbol` (`accept`): a symbol of the source, also with attributes, such as
    /// `AAPL{=d}` for `AAPL`, or the wildcard symbol `*`.
    pub fn accept(&self, symbol: &str) -> Result<bool> {
        let symbol = c_string(symbol, "the symbol")?;
        let (f, mut accepted) = (self.handle.as_ptr(), 0);
        // SAFETY: the filter is live, the symbol is NUL-terminated and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_accept(t, f, symbol.as_ptr(), &mut accepted) })?;
        Ok(accepted != 0)
    }

    /// Checks the source and reads it again if its last modification time has changed or is unknown (`update`),
    /// blocking the calling thread. During a trading session of the option `schedule` it does nothing.
    ///
    /// Returns [`Error::Java`](crate::Error::Java) if the source cannot be read; the filter keeps its symbols, and the
    /// log has the reason. With the option `schedule` a failure is not reported, since it cannot be told from a
    /// skipped update: compare [`get_last_checked`](Self::get_last_checked).
    ///
    /// The listeners of the feed filters that share a [dynamic](Self#dynamic-filters) filter are called on the calling
    /// thread.
    pub fn update(&self) -> Result<()> {
        let f = self.handle.as_ptr();
        // SAFETY: the filter is live.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_update(t, f) })
    }

    /// Reads the source again, whatever its last modification time and the option `schedule` are (`forceUpdate`). It
    /// blocks the calling thread and calls listeners on it as [`update`](Self::update) does.
    ///
    /// Returns [`Error::Java`](crate::Error::Java) if the source cannot be read, also with the option `schedule`; the
    /// filter keeps its symbols. An automatic check of the same dynamic filter at that moment can hide a failure.
    #[doc(alias = "forceUpdate")]
    pub fn force_update(&self) -> Result<()> {
        let f = self.handle.as_ptr();
        // SAFETY: the filter is live.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_forceUpdate(t, f) })
    }

    /// The number of the symbols of the filter (`getNumberOfSymbols`).
    #[doc(alias = "getNumberOfSymbols")]
    pub fn get_number_of_symbols(&self) -> Result<i32> {
        let (f, mut number) = (self.handle.as_ptr(), 0);
        // SAFETY: the filter is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_getNumberOfSymbols(t, f, &mut number) })?;
        Ok(number)
    }

    /// The last modification time of the source that the filter has read, in milliseconds since the Unix epoch, or `0`
    /// if it is unknown (`getLastModified`).
    #[doc(alias = "getLastModified")]
    pub fn get_last_modified(&self) -> Result<i64> {
        let (f, mut time) = (self.handle.as_ptr(), 0);
        // SAFETY: the filter is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_getLastModified(t, f, &mut time) })?;
        Ok(time)
    }

    /// The time when the symbols of the filter were read, in milliseconds since the Unix epoch (`getLastLoaded`). An
    /// update that finds the same symbols keeps it.
    #[doc(alias = "getLastLoaded")]
    pub fn get_last_loaded(&self) -> Result<i64> {
        let (f, mut time) = (self.handle.as_ptr(), 0);
        // SAFETY: the filter is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_getLastLoaded(t, f, &mut time) })?;
        Ok(time)
    }

    /// The time of the last successful check of the source, in milliseconds since the Unix epoch (`getLastChecked`):
    /// every read of the source and every update that finds it unchanged is a check.
    #[doc(alias = "getLastChecked")]
    pub fn get_last_checked(&self) -> Result<i64> {
        let (f, mut time) = (self.handle.as_ptr(), 0);
        // SAFETY: the filter is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_getLastChecked(t, f, &mut time) })?;
        Ok(time)
    }

    /// The update period in milliseconds, the option `update`, or `0` for a filter that is not dynamic
    /// (`getUpdateMillis`).
    #[doc(alias = "getUpdateMillis")]
    pub fn get_update_millis(&self) -> Result<i64> {
        let (f, mut millis) = (self.handle.as_ptr(), 0);
        // SAFETY: the filter is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_getUpdateMillis(t, f, &mut millis) })?;
        Ok(millis)
    }

    /// Whether the filter is [dynamic](Self#dynamic-filters): it has the option `update` with a period above zero
    /// (`isDynamic`).
    #[doc(alias = "isDynamic")]
    pub fn is_dynamic(&self) -> Result<bool> {
        let (f, mut dynamic) = (self.handle.as_ptr(), 0);
        // SAFETY: the filter is live and the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_IPFSymbolFilter_isDynamic(t, f, &mut dynamic) })?;
        Ok(dynamic != 0)
    }
}

impl fmt::Debug for IpfSymbolFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Not the specification: it may have a password.
        f.debug_struct("IpfSymbolFilter").finish_non_exhaustive()
    }
}
