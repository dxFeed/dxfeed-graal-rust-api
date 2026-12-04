//! Instrument profiles that stay in the SDK: the handle of a Java profile and the conversions of its lists.

use std::ffi::c_char;
use std::fmt;
use std::ptr;

use dxfeed_graal_sys as sys;

use crate::error::{Error, JavaException, Result, c_string, list_size};
use crate::handle::Handle;
use crate::ipf::InstrumentProfile;
use crate::isolate::{self, Thread, call};

/// An instrument profile that stays a Java object in the SDK, used through its handle (`InstrumentProfile`).
///
/// [`InstrumentProfile`] is a Rust copy of a profile: reading a file copies every profile out of the SDK, and
/// writing, updating a collector or looking up a schedule copies it back. The methods that take or give these
/// handles, such as [`InstrumentProfileReader::read_from_file_as_handles`],
/// [`InstrumentProfileWriter::write_handles_to_file`],
/// [`InstrumentProfileCollector::update_instrument_profile_handles`] and
/// [`Schedule::get_instance_by_profile_handle`], pass the Java objects instead, which saves the copies on large
/// files: a field is read only when it is asked for. [`to_profile`](Self::to_profile) and
/// [`from_profile`](Self::from_profile) convert between the two.
///
/// Each getter and setter is a call into the SDK, and a text getter copies its string: to read many fields of a
/// profile, [`to_profile`](Self::to_profile) is cheaper. As in Java, a text field that is not set is empty and a
/// number that is not set is zero; dates are day ids.
///
/// A collector stores the Java objects it is given and gives them back in its view and to its listeners, not copies,
/// and such a profile must not be modified. So the collector takes the handles it is given, and gives
/// [`CollectedInstrumentProfile`]s and `&InstrumentProfileHandle`s, which can only be read: modify a
/// [`copy`](Self::copy) instead. Every other handle is the only one of its Java object.
///
/// [`CollectedInstrumentProfile`]: crate::ipf::live::CollectedInstrumentProfile
///
/// [`Display`](fmt::Display) gives the type and the symbol, as Java's `toString`: `STOCK AAPL`. Dropping the value
/// releases the handle; the Java object lives while a collector or another handle refers to it.
///
/// [`InstrumentProfileReader::read_from_file_as_handles`]: crate::ipf::InstrumentProfileReader::read_from_file_as_handles
/// [`InstrumentProfileWriter::write_handles_to_file`]: crate::ipf::InstrumentProfileWriter::write_handles_to_file
/// [`InstrumentProfileCollector::update_instrument_profile_handles`]:
///     crate::ipf::live::InstrumentProfileCollector::update_instrument_profile_handles
/// [`Schedule::get_instance_by_profile_handle`]: crate::schedule::Schedule::get_instance_by_profile_handle
///
/// ```no_run
/// use dxfeed_graal::ipf::{InstrumentProfileReader, InstrumentProfileWriter};
///
/// let profiles = InstrumentProfileReader::new()?.read_from_file_as_handles("profiles.ipf.zip")?;
/// let mut stocks = Vec::new();
/// for profile in &profiles {
///     if profile.get_type()? == "STOCK" {
///         stocks.push(profile);
///     }
/// }
/// InstrumentProfileWriter::new().write_handles_to_file("stocks.ipf.zip", &stocks)?;
/// # Ok::<(), dxfeed_graal::Error>(())
/// ```
pub struct InstrumentProfileHandle {
    handle: Handle<sys::dxfg_v4_instrument_profile_t>,
}

impl InstrumentProfileHandle {
    /// Creates a profile with the default values: empty texts and zero numbers (`new InstrumentProfile()`).
    #[doc(alias = "InstrumentProfile")]
    pub fn new() -> Result<Self> {
        // SAFETY: the out-pointer is valid for writes.
        let handle = Handle::create(|t, out| unsafe { sys::dxfg_v4_InstrumentProfile_new(t, out) })?;
        Ok(InstrumentProfileHandle { handle })
    }

    /// A new profile with the fields of this one, which can be modified apart from it
    /// (`new InstrumentProfile(InstrumentProfile)`).
    #[doc(alias = "InstrumentProfile")]
    pub fn copy(&self) -> Result<Self> {
        let p = self.as_ptr();
        // SAFETY: the profile is live and the out-pointer is valid for writes.
        let handle = Handle::create(|t, out| unsafe { sys::dxfg_v4_InstrumentProfile_newCopy(t, p, out) })?;
        Ok(InstrumentProfileHandle { handle })
    }

    /// Takes ownership of a handle that the SDK returned.
    pub(crate) fn from_handle(handle: Handle<sys::dxfg_v4_instrument_profile_t>) -> Self {
        InstrumentProfileHandle { handle }
    }

    /// The raw pointer, valid while `self` lives.
    pub(crate) fn as_ptr(&self) -> *mut sys::dxfg_v4_instrument_profile_t {
        self.handle.as_ptr()
    }

    /// Whether the profile tells that its instrument was removed: its type is
    /// [`InstrumentProfile::REMOVED`].
    pub fn is_removed(&self) -> Result<bool> {
        Ok(self.get_type()? == InstrumentProfile::REMOVED)
    }

    /// The value of a field by its name, standard or custom, as text; an empty string if it is not set
    /// (`getField`).
    #[doc(alias = "getField")]
    pub fn get_field(&self, name: &str) -> Result<String> {
        let name = c_string(name, "the field name")?;
        let p = self.as_ptr();
        // SAFETY: the profile and the name are live; the out-pointer is valid for writes.
        isolate::out_string("InstrumentProfile", |t, out| unsafe {
            sys::dxfg_v4_InstrumentProfile_getField(t, p, name.as_ptr(), out)
        })
    }

    /// Sets a field by its name, standard or custom, from text (`setField`).
    ///
    /// A numeric or date field parses the text as Java does; text that does not parse returns [`Error::Java`].
    #[doc(alias = "setField")]
    pub fn set_field(&mut self, name: &str, value: &str) -> Result<()> {
        let name = c_string(name, "the field name")?;
        let value = c_string(value, "the field value")?;
        let p = self.as_ptr();
        // SAFETY: the profile and the strings are live.
        call(|t| unsafe { sys::dxfg_v4_InstrumentProfile_setField(t, p, name.as_ptr(), value.as_ptr()) })
    }

    /// The value of a field by its name as a number (`getNumericField`): a numeric standard field, a date as its
    /// day id, or a custom field parsed as a number, `0` if it is empty.
    ///
    /// A textual standard field or a custom value that does not parse returns [`Error::Java`].
    #[doc(alias = "getNumericField")]
    pub fn get_numeric_field(&self, name: &str) -> Result<f64> {
        let name = c_string(name, "the field name")?;
        let mut value = 0.0;
        let p = self.as_ptr();
        // SAFETY: the profile and the name are live; the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_InstrumentProfile_getNumericField(t, p, name.as_ptr(), &mut value) })?;
        Ok(value)
    }

    /// Sets a field by its name from a number (`setNumericField`); a textual standard field returns
    /// [`Error::Java`].
    #[doc(alias = "setNumericField")]
    pub fn set_numeric_field(&mut self, name: &str, value: f64) -> Result<()> {
        let name = c_string(name, "the field name")?;
        let p = self.as_ptr();
        // SAFETY: the profile and the name are live.
        call(|t| unsafe { sys::dxfg_v4_InstrumentProfile_setNumericField(t, p, name.as_ptr(), value) })
    }

    /// The value of a field by its name as a day id (`getDateField`): a date standard field, or a custom field
    /// parsed as a date, `0` if it is empty.
    ///
    /// A field that is not a date returns [`Error::Java`].
    #[doc(alias = "getDateField")]
    pub fn get_date_field(&self, name: &str) -> Result<i32> {
        let name = c_string(name, "the field name")?;
        let mut value = 0;
        let p = self.as_ptr();
        // SAFETY: the profile and the name are live; the out-pointer is valid for writes.
        call(|t| unsafe { sys::dxfg_v4_InstrumentProfile_getDateField(t, p, name.as_ptr(), &mut value) })?;
        Ok(value)
    }

    /// Sets a field by its name from a day id (`setDateField`); a field that is not a date returns
    /// [`Error::Java`].
    #[doc(alias = "setDateField")]
    pub fn set_date_field(&mut self, name: &str, day_id: i32) -> Result<()> {
        let name = c_string(name, "the field name")?;
        let p = self.as_ptr();
        // SAFETY: the profile and the name are live.
        call(|t| unsafe { sys::dxfg_v4_InstrumentProfile_setDateField(t, p, name.as_ptr(), day_id) })
    }

    /// The names of the custom fields that have values (`getNonEmptyCustomFieldNames`).
    #[doc(alias = "getNonEmptyCustomFieldNames")]
    pub fn get_non_empty_custom_field_names(&self) -> Result<Vec<String>> {
        let p = self.as_ptr();
        // SAFETY: the profile is live and the out-pointer is valid for writes.
        isolate::out_string_list("InstrumentProfile", |t, out| unsafe {
            sys::dxfg_v4_InstrumentProfile_getNonEmptyCustomFieldNames(t, p, out)
        })
    }
}

/// A getter of a text field.
fn get_text(
    p: *mut sys::dxfg_v4_instrument_profile_t,
    f: unsafe extern "C" fn(Thread, *mut sys::dxfg_v4_instrument_profile_t, *mut *const c_char) -> i32,
) -> Result<String> {
    // SAFETY: the caller passes a live profile and its getter; the out-pointer is valid for writes.
    isolate::out_string("InstrumentProfile", |t, out| unsafe { f(t, p, out) })
}

/// A setter of a text field.
fn set_text(
    p: *mut sys::dxfg_v4_instrument_profile_t,
    value: &str,
    f: unsafe extern "C" fn(Thread, *mut sys::dxfg_v4_instrument_profile_t, *const c_char) -> i32,
) -> Result<()> {
    let value = c_string(value, "the field value")?;
    // SAFETY: the caller passes a live profile and its setter; the value is live.
    call(|t| unsafe { f(t, p, value.as_ptr()) })
}

/// A getter of a number field of type `T`.
fn get_number<T: Default>(
    p: *mut sys::dxfg_v4_instrument_profile_t,
    f: unsafe extern "C" fn(Thread, *mut sys::dxfg_v4_instrument_profile_t, *mut T) -> i32,
) -> Result<T> {
    let mut value = T::default();
    // SAFETY: the caller passes a live profile and its getter; the out-pointer is valid for writes.
    call(|t| unsafe { f(t, p, &mut value) })?;
    Ok(value)
}

/// A setter of a number field of type `T`.
fn set_number<T>(
    p: *mut sys::dxfg_v4_instrument_profile_t,
    value: T,
    f: unsafe extern "C" fn(Thread, *mut sys::dxfg_v4_instrument_profile_t, T) -> i32,
) -> Result<()> {
    // SAFETY: the caller passes a live profile and its setter.
    call(|t| unsafe { f(t, p, value) })
}

/// The accessors of the standard fields: the field of [`InstrumentProfile`], the Rust and Java names of the getter
/// and the setter, the SDK functions, the kind and the description.
macro_rules! accessors {
    ($($field:ident: $get:ident $jget:literal $sget:ident, $set:ident $jset:literal $sset:ident, $kind:ident,
        $what:literal;)*) => {
        impl InstrumentProfileHandle {
            $(
                #[doc = concat!("The ", $what, " (`", $jget, "`).")]
                #[doc(alias = $jget)]
                pub fn $get(&self) -> Result<accessors!(@type $kind)> {
                    accessors!(@get $kind, self.as_ptr(), sys::$sget)
                }

                #[doc = concat!("Sets the ", $what, " (`", $jset, "`).")]
                #[doc(alias = $jset)]
                pub fn $set(&mut self, value: accessors!(@arg $kind)) -> Result<()> {
                    accessors!(@set $kind, self.as_ptr(), value, sys::$sset)
                }
            )*

            /// Copies the profile into an [`InstrumentProfile`], its standard fields and its custom fields with
            /// values.
            pub fn to_profile(&self) -> Result<InstrumentProfile> {
                let mut profile = InstrumentProfile {
                    $($field: self.$get()?,)*
                    ..InstrumentProfile::default()
                };
                for name in self.get_non_empty_custom_field_names()? {
                    let value = self.get_field(&name)?;
                    profile.custom_fields.insert(name, value);
                }
                Ok(profile)
            }

            /// A new Java profile with the fields of `profile`; its custom fields with empty values are skipped, as
            /// the SDK does not keep them.
            pub fn from_profile(profile: &InstrumentProfile) -> Result<Self> {
                let mut handle = InstrumentProfileHandle::new()?;
                // A new profile has the default values: set only the others.
                $(if !accessors!(@default $kind, profile.$field) {
                    handle.$set(accessors!(@pass $kind, profile.$field))?;
                })*
                for (name, value) in &profile.custom_fields {
                    if !value.is_empty() {
                        handle.set_field(name, value)?;
                    }
                }
                Ok(handle)
            }
        }
    };
    (@type text) => { String };
    (@type int) => { i32 };
    (@type number) => { f64 };
    (@arg text) => { &str };
    (@arg int) => { i32 };
    (@arg number) => { f64 };
    (@get text, $p:expr, $f:path) => { get_text($p, $f) };
    (@get $kind:ident, $p:expr, $f:path) => { get_number($p, $f) };
    (@set text, $p:expr, $v:ident, $f:path) => { set_text($p, $v, $f) };
    (@set $kind:ident, $p:expr, $v:ident, $f:path) => { set_number($p, $v, $f) };
    (@default text, $v:expr) => { $v.is_empty() };
    (@default int, $v:expr) => { $v == 0 };
    // Not `-0.0`, which Java's equals tells from `0.0`.
    (@default number, $v:expr) => { $v.to_bits() == 0 };
    (@pass text, $v:expr) => { &$v };
    (@pass $kind:ident, $v:expr) => { $v };
}

accessors! {
    instrument_type: get_type "getType" dxfg_v4_InstrumentProfile_getType,
        set_type "setType" dxfg_v4_InstrumentProfile_setType, text,
        "type of the instrument, such as `STOCK`, `FUTURE`, `OPTION` or `REMOVED`";
    symbol: get_symbol "getSymbol" dxfg_v4_InstrumentProfile_getSymbol,
        set_symbol "setSymbol" dxfg_v4_InstrumentProfile_setSymbol, text,
        "identifier of the instrument in dxFeed, such as `AAPL`";
    description: get_description "getDescription" dxfg_v4_InstrumentProfile_getDescription,
        set_description "setDescription" dxfg_v4_InstrumentProfile_setDescription, text,
        "description of the instrument";
    local_symbol: get_local_symbol "getLocalSymbol" dxfg_v4_InstrumentProfile_getLocalSymbol,
        set_local_symbol "setLocalSymbol" dxfg_v4_InstrumentProfile_setLocalSymbol, text,
        "identifier of the instrument in the national language";
    local_description: get_local_description "getLocalDescription" dxfg_v4_InstrumentProfile_getLocalDescription,
        set_local_description "setLocalDescription" dxfg_v4_InstrumentProfile_setLocalDescription, text,
        "description of the instrument in the national language";
    country: get_country "getCountry" dxfg_v4_InstrumentProfile_getCountry,
        set_country "setCountry" dxfg_v4_InstrumentProfile_setCountry, text,
        "country of origin, an ISO 3166-1 alpha-2 code";
    opol: get_opol "getOPOL" dxfg_v4_InstrumentProfile_getOPOL,
        set_opol "setOPOL" dxfg_v4_InstrumentProfile_setOPOL, text,
        "official place of listing, a Market Identifier Code";
    exchange_data: get_exchange_data "getExchangeData" dxfg_v4_InstrumentProfile_getExchangeData,
        set_exchange_data "setExchangeData" dxfg_v4_InstrumentProfile_setExchangeData, text,
        "exchange-specific data, such as the Reuters code";
    exchanges: get_exchanges "getExchanges" dxfg_v4_InstrumentProfile_getExchanges,
        set_exchanges "setExchanges" dxfg_v4_InstrumentProfile_setExchanges, text,
        "exchanges where the instrument is traded, Market Identifier Codes separated by `;`";
    currency: get_currency "getCurrency" dxfg_v4_InstrumentProfile_getCurrency,
        set_currency "setCurrency" dxfg_v4_InstrumentProfile_setCurrency, text,
        "currency of quotation, pricing and trading, an ISO 4217 code";
    base_currency: get_base_currency "getBaseCurrency" dxfg_v4_InstrumentProfile_getBaseCurrency,
        set_base_currency "setBaseCurrency" dxfg_v4_InstrumentProfile_setBaseCurrency, text,
        "base currency of a currency pair, an ISO 4217 code";
    cfi: get_cfi "getCFI" dxfg_v4_InstrumentProfile_getCFI,
        set_cfi "setCFI" dxfg_v4_InstrumentProfile_setCFI, text,
        "Classification of Financial Instruments code";
    isin: get_isin "getISIN" dxfg_v4_InstrumentProfile_getISIN,
        set_isin "setISIN" dxfg_v4_InstrumentProfile_setISIN, text,
        "International Securities Identifying Number";
    sedol: get_sedol "getSEDOL" dxfg_v4_InstrumentProfile_getSEDOL,
        set_sedol "setSEDOL" dxfg_v4_InstrumentProfile_setSEDOL, text,
        "Stock Exchange Daily Official List code";
    cusip: get_cusip "getCUSIP" dxfg_v4_InstrumentProfile_getCUSIP,
        set_cusip "setCUSIP" dxfg_v4_InstrumentProfile_setCUSIP, text,
        "Committee on Uniform Security Identification Procedures code";
    icb: get_icb "getICB" dxfg_v4_InstrumentProfile_getICB,
        set_icb "setICB" dxfg_v4_InstrumentProfile_setICB, int,
        "Industry Classification Benchmark number";
    sic: get_sic "getSIC" dxfg_v4_InstrumentProfile_getSIC,
        set_sic "setSIC" dxfg_v4_InstrumentProfile_setSIC, int,
        "Standard Industrial Classification number";
    multiplier: get_multiplier "getMultiplier" dxfg_v4_InstrumentProfile_getMultiplier,
        set_multiplier "setMultiplier" dxfg_v4_InstrumentProfile_setMultiplier, number,
        "market value multiplier";
    product: get_product "getProduct" dxfg_v4_InstrumentProfile_getProduct,
        set_product "setProduct" dxfg_v4_InstrumentProfile_setProduct, text,
        "product of futures and options on futures, such as `/YG`";
    underlying: get_underlying "getUnderlying" dxfg_v4_InstrumentProfile_getUnderlying,
        set_underlying "setUnderlying" dxfg_v4_InstrumentProfile_setUnderlying, text,
        "primary underlying symbol of options";
    spc: get_spc "getSPC" dxfg_v4_InstrumentProfile_getSPC,
        set_spc "setSPC" dxfg_v4_InstrumentProfile_setSPC, number,
        "shares per contract of options";
    additional_underlyings: get_additional_underlyings "getAdditionalUnderlyings"
        dxfg_v4_InstrumentProfile_getAdditionalUnderlyings,
        set_additional_underlyings "setAdditionalUnderlyings" dxfg_v4_InstrumentProfile_setAdditionalUnderlyings, text,
        "additional underlyings of options, such as `SE 50; FIS 53; US$ 45.46`";
    mmy: get_mmy "getMMY" dxfg_v4_InstrumentProfile_getMMY,
        set_mmy "setMMY" dxfg_v4_InstrumentProfile_setMMY, text,
        "maturity month-year, such as `201406`";
    expiration: get_expiration "getExpiration" dxfg_v4_InstrumentProfile_getExpiration,
        set_expiration "setExpiration" dxfg_v4_InstrumentProfile_setExpiration, int,
        "day id of the expiration";
    last_trade: get_last_trade "getLastTrade" dxfg_v4_InstrumentProfile_getLastTrade,
        set_last_trade "setLastTrade" dxfg_v4_InstrumentProfile_setLastTrade, int,
        "day id of the last trading day";
    strike: get_strike "getStrike" dxfg_v4_InstrumentProfile_getStrike,
        set_strike "setStrike" dxfg_v4_InstrumentProfile_setStrike, number,
        "strike price of options";
    option_type: get_option_type "getOptionType" dxfg_v4_InstrumentProfile_getOptionType,
        set_option_type "setOptionType" dxfg_v4_InstrumentProfile_setOptionType, text,
        "type of an option, such as `STAN` or `LEAP`";
    expiration_style: get_expiration_style "getExpirationStyle" dxfg_v4_InstrumentProfile_getExpirationStyle,
        set_expiration_style "setExpirationStyle" dxfg_v4_InstrumentProfile_setExpirationStyle, text,
        "expiration cycle style, such as `Weeklys` or `Quarterlys`";
    settlement_style: get_settlement_style "getSettlementStyle" dxfg_v4_InstrumentProfile_getSettlementStyle,
        set_settlement_style "setSettlementStyle" dxfg_v4_InstrumentProfile_setSettlementStyle, text,
        "settlement price determination style, such as `Open` or `Close`";
    price_increments: get_price_increments "getPriceIncrements" dxfg_v4_InstrumentProfile_getPriceIncrements,
        set_price_increments "setPriceIncrements" dxfg_v4_InstrumentProfile_setPriceIncrements, text,
        "minimum allowed price increments with the price ranges they apply to";
    trading_hours: get_trading_hours "getTradingHours" dxfg_v4_InstrumentProfile_getTradingHours,
        set_trading_hours "setTradingHours" dxfg_v4_InstrumentProfile_setTradingHours, text,
        "trading hours specification";
}

impl fmt::Display for InstrumentProfileHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.handle.to_java_string() {
            Ok(text) => f.write_str(&text),
            Err(error) => write!(f, "InstrumentProfile(<{error}>)"),
        }
    }
}

/// Lets the writer take handles, references to them and [`CollectedInstrumentProfile`]s alike.
///
/// [`CollectedInstrumentProfile`]: crate::ipf::live::CollectedInstrumentProfile
impl AsRef<InstrumentProfileHandle> for InstrumentProfileHandle {
    fn as_ref(&self) -> &InstrumentProfileHandle {
        self
    }
}

impl fmt::Debug for InstrumentProfileHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "InstrumentProfileHandle({self})")
    }
}

/// Takes the profiles of an SDK list of handles and releases the list itself.
///
/// # Safety
///
/// `list` must be a live list that the caller owns, with handles that nothing else releases.
pub(crate) unsafe fn take_handles(
    what: &'static str,
    list: *mut sys::dxfg_v4_instrument_profile_list,
) -> Result<Vec<InstrumentProfileHandle>> {
    // SAFETY: the caller guarantees that the list is live; it has `size` handles, or none and maybe a NULL array.
    let handles: Vec<_> = unsafe {
        let l = &*list;
        match usize::try_from(l.size) {
            Ok(size) if size > 0 && !l.elements.is_null() => std::slice::from_raw_parts(l.elements, size)
                .iter()
                .map(|&raw| Handle::from_raw(raw).map(InstrumentProfileHandle::from_handle))
                .collect(),
            _ => Vec::new(),
        }
    };
    // SAFETY: the handles are taken above, so only the list is released, once.
    crate::error_manager::report_release(
        what,
        call(|t| unsafe { sys::dxfg_v4_instrument_profile_list_wrapper_release(t, list) }),
    );
    // A NULL element fails the whole list; the handles taken are released as they drop.
    handles
        .into_iter()
        .map(|h| h.ok_or_else(|| Error::Java(JavaException::null_result())))
        .collect()
}

/// An SDK list of handles that borrows them, for the functions that only read it.
pub(crate) struct HandleList {
    pub(crate) list: sys::dxfg_v4_instrument_profile_list,
    _elements: Vec<*mut sys::dxfg_v4_instrument_profile_t>,
}

impl HandleList {
    /// The list of `profiles`, valid while they live.
    pub(crate) fn new(profiles: &[impl AsRef<InstrumentProfileHandle>]) -> Result<Self> {
        let mut elements: Vec<_> = profiles.iter().map(|p| p.as_ref().as_ptr()).collect();
        let list = sys::dxfg_v4_instrument_profile_list {
            size: list_size(elements.len(), "profiles")?,
            elements: if elements.is_empty() {
                ptr::null_mut()
            } else {
                elements.as_mut_ptr()
            },
        };
        Ok(HandleList {
            list,
            _elements: elements,
        })
    }
}
