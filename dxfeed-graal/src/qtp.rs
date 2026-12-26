//! The QTP writer of the SDK: QD records written by native code without the isolate, into QD tapes and to QD peers over
//! the network (experimental).
//!
//! A [`QtpWriter`] writes the records of the default dxFeed scheme of the QD version of the library ([`qd_version`])
//! to the parts of its address: tape files, as QD writes them for the same records and batches, and
//! network parts, which send the records to a QD hub or a dxFeed endpoint. It runs no Java code, needs no isolate and
//! costs a few nanoseconds per call; threads of the writer write the files and the connections.
//!
//! The records and their fields are those of QD, not events: a record is found by name with [`QtpRecord::find`]
//! (`Quote`, `Trade`, `Quote&Q`, `Trade.1min`), and the fields that a writer numbers, such as `BidPrice`, with
//! [`QtpWriter::find_field`] or [`QtpWriter::find_fields`]. [`QtpRecord::fields`] lists the fields of the scheme
//! with their [`SerialType`]s, which decide the setter of each field. A [`QtpScheme`] describes other records and
//! fields for a writer.
//!
//! A record is written by calls: [`begin_record`](QtpWriter::begin_record), the setters of its fields (a field that
//! is not set is 0, or the null string), and [`end_record`](QtpWriter::end_record);
//! [`end_batch`](QtpWriter::end_batch) ends a batch of records, as one `publish_events` call does in QD. Or it is
//! written in a batch: [`write_batch`](QtpWriter::write_batch) takes [`BatchRecord`]s. The two ways make the same
//! bytes and can be mixed on a writer.
//!
//! The module needs the cargo feature `experimental`: the SDK functions are experimental and may change in a minor
//! release.
//!
//! ```no_run
//! use dxfeed_graal::event::EventFlags;
//! use dxfeed_graal::qtp::{QtpRecord, QtpWriter};
//!
//! let quote = QtpRecord::find("Quote").expect("the scheme has Quote");
//! // A tape, and a peer that connects to the port 7400.
//! let mut writer = QtpWriter::open("(tape:quotes.qds)(:7400)")?;
//! let fields = writer.find_fields(quote, &["BidPrice", "AskPrice"])?;
//! writer.begin_record(quote, "AAPL", EventFlags::empty(), 0)?;
//! writer.set_double(fields[0], 189.5)?;
//! writer.set_double(fields[1], 189.52)?;
//! writer.end_record()?;
//! writer.end_batch()?;
//! writer.close()?;
//! # Ok::<(), dxfeed_graal::Error>(())
//! ```

use std::ffi::{CStr, CString, c_char};
use std::fmt;
use std::mem;
use std::ptr::{self, NonNull};

use dxfeed_graal_sys as sys;

use crate::error::{Error, Result, c_string, list_size};
use crate::event::EventFlags;

/// The size of the buffers for the messages of the errors of the writer.
const MESSAGE_SIZE: usize = 4096;

/// Tells whether the library has the writer: the module works only when it does.
///
/// Needs no isolate. The libraries of the supported platforms have the writer.
pub fn is_available() -> bool {
    let mut available = 0;
    // SAFETY: the pointer is valid for the call.
    let result = unsafe { sys::dxfg_v4_qtp_is_available(&mut available) };
    result == 0 && available != 0
}

/// The version of QD whose default dxFeed scheme the writer writes, as the header of a tape has it, e.g. `QDS-3.360`.
pub fn qd_version() -> &'static str {
    let mut version = ptr::null();
    // SAFETY: the pointer is valid for the call; the string is static data of the library.
    let result = unsafe { sys::dxfg_v4_qtp_get_qd_version(&mut version) };
    static_str(result, version)
}

/// Calls a function of the SDK that writes the message of its error into a buffer of the size given.
fn call_with_message(code: QtpErrorCode, call: impl FnOnce(*mut c_char, i32) -> i32) -> Result<()> {
    let mut message = vec![0u8; MESSAGE_SIZE];
    if call(message.as_mut_ptr().cast(), MESSAGE_SIZE as i32) == 0 {
        Ok(())
    } else {
        Err(Error::Qtp(QtpError::new(code, buffer_message(&message))))
    }
}

fn no_part(part: usize) -> Error {
    Error::InvalidArgument(format!("the address has no part {part}"))
}

/// A string of the library, which stays valid while the library is loaded; it never unloads under the crate.
fn static_str(result: i32, s: *const c_char) -> &'static str {
    if result != 0 || s.is_null() {
        return "";
    }
    // SAFETY: the SDK returned a NUL-terminated string that lives as long as the library.
    unsafe { CStr::from_ptr(s) }.to_str().unwrap_or("")
}

/// A number of the SDK for a Rust index or length: one that does not fit is passed as -1, which the SDK rejects as an
/// invalid argument in the same way as any other wrong value, so the state of a record follows its rules.
fn c_int(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(-1)
}

/// A record of a scheme, such as `Quote` or `Trade.1min` (a QD record, not an event type): its number for the writers
/// of that scheme.
///
/// The functions of this type know the default dxFeed scheme, whose records have the same number for every writer of
/// [`QtpWriter::open`]. A record of a [`QtpScheme`] is for the writers opened with that scheme:
/// [`QtpWriter::record_name`] and [`QtpWriter::fields`] tell its name and fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QtpRecord(i32);

impl QtpRecord {
    /// Finds a record of the default scheme by its name, e.g. `Quote`, `Quote&Q` or `Trade.1min`; `None` when it has no
    /// such record.
    pub fn find(name: &str) -> Option<QtpRecord> {
        let name = CString::new(name).ok()?;
        let mut record = 0;
        // SAFETY: the pointers are valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_find_record(name.as_ptr(), &mut record) };
        (result == 0).then_some(QtpRecord(record))
    }

    /// All the records of the default scheme, in its order.
    ///
    /// `Message` and `Configuration` are among them. Each has a field with a serialized Java object
    /// ([`SerialType::SerialObject`]), which [`QtpWriter::set_bytes`] sets and a text tape cannot write: a writer with
    /// a text tape fails [`QtpWriter::begin_record`] for them.
    pub fn all() -> impl ExactSizeIterator<Item = QtpRecord> {
        let mut count = 0;
        // SAFETY: the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_get_record_count(&mut count) };
        let count = if result == 0 { count.max(0) } else { 0 };
        (0..count).map(QtpRecord)
    }

    /// The number of the record in the scheme, from 0.
    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// The name of the record in the default scheme; empty for a number that the scheme does not have.
    pub fn name(self) -> &'static str {
        let mut name = ptr::null();
        // SAFETY: the SDK checks the range of the record; the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_get_record_name(self.0, &mut name) };
        static_str(result, name)
    }

    /// The fields of the record in the default scheme that a tape carries, in their order, without the second halves of
    /// the 64-bit fields.
    ///
    /// These are the fields of the scheme: a writer opened with `time=field` numbers its fields with `EventTime` and
    /// `EventSequence` first, so the field `i` here is its field `i + 2`. Find the fields of a writer with
    /// [`QtpWriter::find_field`].
    pub fn fields(self) -> impl ExactSizeIterator<Item = QtpField<'static>> {
        let mut count = 0;
        // SAFETY: the SDK checks the range of the record; the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_get_field_count(self.0, &mut count) };
        let count = if result == 0 { count.max(0) } else { 0 };
        (0..count).map(move |field| {
            let mut name = ptr::null();
            let mut serial_type = 0;
            // SAFETY: the record and the field are in range; the pointers are valid for the calls.
            let (name_result, type_result) = unsafe {
                (
                    sys::dxfg_v4_qtp_get_field_name(self.0, field, &mut name),
                    sys::dxfg_v4_qtp_get_field_serial_type(self.0, field, &mut serial_type),
                )
            };
            QtpField {
                name: static_str(name_result, name),
                serial_type: if type_result == 0 {
                    SerialType::from_id(serial_type)
                } else {
                    SerialType::Other(-1)
                },
            }
        })
    }
}

impl fmt::Display for QtpRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A field of a record of a scheme: its name, the one of the header of a text tape, and its serial type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QtpField<'a> {
    name: &'a str,
    serial_type: SerialType,
}

impl<'a> QtpField<'a> {
    /// The name of the field, e.g. `BidPrice`.
    pub fn name(&self) -> &'a str {
        self.name
    }

    /// The serial type of the field, which decides the setter that takes it.
    pub fn serial_type(&self) -> SerialType {
        self.serial_type
    }
}

/// The serial type of a field of a QD record (`SerialFieldType` of QD), which decides the setter of the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SerialType {
    /// `VOID`: a field without bytes in a tape, which only a [`QtpScheme`] has.
    Void,
    /// `UTF_CHAR`: a char, set with [`QtpWriter::set_int`] (a code point) or [`QtpWriter::set_string`].
    UtfChar,
    /// `COMPACT_INT`: an int, set with [`QtpWriter::set_int`].
    CompactInt,
    /// `UTF_CHAR_ARRAY`: a string or the null string, set with [`QtpWriter::set_string`].
    UtfCharArray,
    /// `DECIMAL`: the raw int of QD's `Decimal`, set with [`QtpWriter::set_int`] or from a double with
    /// [`QtpWriter::set_double`].
    Decimal,
    /// `SHORT_STRING`: up to 4 chars from U+0001 to U+00FF, set with [`QtpWriter::set_string`] or as the code of
    /// QD's `ShortString.encode` with [`QtpWriter::set_int`].
    ShortString,
    /// `TIME_SECONDS`: seconds since the epoch, set with [`QtpWriter::set_int`].
    TimeSeconds,
    /// `SEQUENCE`: a sequence, set with [`QtpWriter::set_int`].
    Sequence,
    /// `DATE`: a day id, set with [`QtpWriter::set_int`].
    Date,
    /// `LONG`: a long, set with [`QtpWriter::set_long`].
    Long,
    /// `WIDE_DECIMAL`: the raw long of QD's `WideDecimal`, set with [`QtpWriter::set_wide_decimal`] or from a double
    /// with [`QtpWriter::set_double`].
    WideDecimal,
    /// `TIME_MILLIS`: milliseconds since the epoch, set with [`QtpWriter::set_long`].
    TimeMillis,
    /// `SERIAL_OBJECT`: a serialized Java object, set with [`QtpWriter::set_bytes`].
    SerialObject,
    /// Another identifier of a serial type.
    Other(i32),
}

impl SerialType {
    /// The serial type of an identifier of QD (`SerialFieldType.getId()`).
    pub const fn from_id(id: i32) -> SerialType {
        match id {
            0 => SerialType::Void,
            2 => SerialType::UtfChar,
            8 => SerialType::CompactInt,
            10 => SerialType::UtfCharArray,
            24 => SerialType::Decimal,
            40 => SerialType::ShortString,
            56 => SerialType::TimeSeconds,
            72 => SerialType::Sequence,
            88 => SerialType::Date,
            104 => SerialType::Long,
            120 => SerialType::WideDecimal,
            152 => SerialType::TimeMillis,
            249 => SerialType::SerialObject,
            other => SerialType::Other(other),
        }
    }

    /// The identifier of QD (`SerialFieldType.getId()`), e.g. 120 for `WIDE_DECIMAL`.
    pub const fn id(self) -> i32 {
        match self {
            SerialType::Void => 0,
            SerialType::UtfChar => 2,
            SerialType::CompactInt => 8,
            SerialType::UtfCharArray => 10,
            SerialType::Decimal => 24,
            SerialType::ShortString => 40,
            SerialType::TimeSeconds => 56,
            SerialType::Sequence => 72,
            SerialType::Date => 88,
            SerialType::Long => 104,
            SerialType::WideDecimal => 120,
            SerialType::TimeMillis => 152,
            SerialType::SerialObject => 249,
            SerialType::Other(id) => id,
        }
    }
}

/// The kind of an error of the writer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum QtpErrorCode {
    /// The writer could not be opened ([`QtpWriter::open`]): a malformed address, an option or a value that the
    /// writer does not support, a file that cannot be created, a port that cannot be opened or no memory; the message
    /// tells which.
    Open,
    /// A [`QtpScheme`] cannot take a record or a field; the message tells why.
    Scheme,
    /// An argument is wrong: an index out of range, a field of another serial type, a value out of range or a string
    /// that the field cannot take.
    InvalidArgument,
    /// The call cannot be made in the current state of the writer: no record open, a record already open, or a closed
    /// writer.
    InvalidState,
    /// The file of a tape cannot be written; the message has the error of the system. It is sticky: every later call
    /// and [`QtpWriter::close`] return it.
    Io,
    /// The writer cannot allocate memory. For a text tape that its file thread cannot format, it is sticky, as
    /// [`Io`](Self::Io).
    OutOfMemory,
    /// Another code of the SDK.
    Other(i32),
}

impl QtpErrorCode {
    fn from_code(code: i32) -> Option<QtpErrorCode> {
        Some(match code as u32 {
            sys::DXFG_V4_QTP_ERROR_NONE => return None,
            sys::DXFG_V4_QTP_ERROR_INVALID_ARGUMENT => QtpErrorCode::InvalidArgument,
            sys::DXFG_V4_QTP_ERROR_INVALID_STATE => QtpErrorCode::InvalidState,
            sys::DXFG_V4_QTP_ERROR_IO => QtpErrorCode::Io,
            sys::DXFG_V4_QTP_ERROR_OUT_OF_MEMORY => QtpErrorCode::OutOfMemory,
            _ => QtpErrorCode::Other(code),
        })
    }
}

/// An error of the writer: its kind and the message of the SDK, and for [`QtpWriter::write_batch`] the outcome
/// of each record. It is [`Error::Qtp`] in the results of the module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtpError {
    code: QtpErrorCode,
    message: String,
    record_errors: Vec<Option<QtpErrorCode>>,
}

impl QtpError {
    fn new(code: QtpErrorCode, message: String) -> Self {
        QtpError {
            code,
            message,
            record_errors: Vec::new(),
        }
    }

    /// The kind of the error.
    pub fn code(&self) -> QtpErrorCode {
        self.code
    }

    /// The message of the SDK.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// For an error of [`QtpWriter::write_batch`], the outcome of each of its records: `None` for a record that was
    /// written, else the kind of its error. Empty for the other calls.
    ///
    /// An error of the file thread may come only when the batch is ended, after every record: then each record has
    /// `None` and the error is the one of the call.
    pub fn record_errors(&self) -> &[Option<QtpErrorCode>] {
        &self.record_errors
    }
}

impl fmt::Display for QtpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "QTP writer: {}", self.message)
    }
}

impl std::error::Error for QtpError {}

/// The outcome of [`QtpWriter::close`] without an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CloseOutcome {
    /// Every record that was ended is written to the tapes.
    Written,
    /// A record was open: it is not written, the rest is.
    RecordDiscarded,
}

/// The value of a field in a [`BatchRecord`].
///
/// The type of the field decides how the bytes of a [`String`](Self::String) or [`Bytes`](Self::Bytes) are written, so
/// take the variant of that type: the SDK does not tell one from the other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QtpValue<'a> {
    /// A number: the raw value of a `LONG`, `TIME_MILLIS` or `WIDE_DECIMAL` field, or the int of the other fields that
    /// [`QtpWriter::set_int`] takes, from `i32::MIN` to `i32::MAX`.
    Number(i64),
    /// A string of a `UTF_CHAR_ARRAY`, `UTF_CHAR` or `SHORT_STRING` field, as [`QtpWriter::set_string`] takes it;
    /// `""` is the empty string.
    String(&'a str),
    /// The bytes of a `SERIAL_OBJECT` field, as [`QtpWriter::set_bytes`] takes them.
    Bytes(&'a [u8]),
    /// The value of a field that is not set: the null string of a `UTF_CHAR_ARRAY` field, the null object of a
    /// `SERIAL_OBJECT` field, 0 for the others.
    Null,
}

/// A record of [`QtpWriter::write_batch`]: the arguments of [`QtpWriter::begin_record`] and the values of its fields.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatchRecord<'a> {
    /// The record.
    pub record: QtpRecord,
    /// The symbol.
    pub symbol: &'a str,
    /// The event flags, as [`QtpWriter::begin_record`] takes them.
    pub event_flags: EventFlags,
    /// The time of the event in milliseconds since the epoch, 0 for none, as [`QtpWriter::begin_record`] takes it.
    pub time_millis: i64,
    /// The values of the fields 0 to `values.len() - 1` of the writer, numbered as [`QtpWriter::find_field`] numbers
    /// them; the fields after them are not set. With `time=field` the first two are `EventTime` and `EventSequence`:
    /// when both are 0 or [`Null`](QtpValue::Null), they take the time of `time_millis`.
    pub values: &'a [QtpValue<'a>],
}

impl<'a> BatchRecord<'a> {
    /// A record without event flags and time.
    pub fn new(record: QtpRecord, symbol: &'a str, values: &'a [QtpValue<'a>]) -> Self {
        BatchRecord {
            record,
            symbol,
            event_flags: EventFlags::empty(),
            time_millis: 0,
            values,
        }
    }
}

/// The state and the counters of a part of a writer ([`QtpWriter::part_status`]).
///
/// The counters are those of a network part, in records since the open; a tape has them all 0. They are read one by
/// one, so they may not add up while records are written. After [`QtpWriter::close`] every record is in exactly one of
/// `sent`, `filtered`, `conflated`, `dropped_no_connection` and `dropped_pressure`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PartStatus {
    /// The kind of the part.
    pub kind: PartKind,
    /// The state of the part.
    pub state: PartState,
    /// The port of a part that listens, the one that the system took for `:0`; 0 for the others.
    pub port: u16,
    /// The records written to the connection.
    pub sent: u64,
    /// The records that a newer record of the same symbol replaced before they were sent, because the peer reads slower
    /// than the writer writes.
    pub conflated: u64,
    /// The records dropped without a connection that streams.
    pub dropped_no_connection: u64,
    /// The records dropped because the buffer of the part was full.
    pub dropped_pressure: u64,
    /// The records that the peer had not subscribed to.
    pub filtered: u64,
    /// The connections after the first one.
    pub reconnects: u64,
    /// The records that wait now for the buffer to have room, the latest one of each symbol.
    pub conflation_table_size: u64,
}

impl PartStatus {
    fn from_native(status: &sys::dxfg_v4_qtp_part_status_t) -> Self {
        let counter = |value: i64| u64::try_from(value).unwrap_or(0);
        PartStatus {
            kind: match status.kind as u32 {
                sys::DXFG_V4_QTP_PART_TAPE => PartKind::Tape,
                sys::DXFG_V4_QTP_PART_CONNECT => PartKind::Connect,
                sys::DXFG_V4_QTP_PART_LISTEN => PartKind::Listen,
                _ => PartKind::Other(status.kind),
            },
            state: match status.state as u32 {
                sys::DXFG_V4_QTP_PART_STATE_NO_CONNECTION => PartState::NoConnection,
                sys::DXFG_V4_QTP_PART_STATE_HANDSHAKE => PartState::Handshake,
                sys::DXFG_V4_QTP_PART_STATE_STREAMING => PartState::Streaming,
                sys::DXFG_V4_QTP_PART_STATE_PEER_REJECTS => PartState::PeerRejects,
                sys::DXFG_V4_QTP_PART_STATE_OPEN => PartState::Open,
                _ => PartState::Other(status.state),
            },
            port: u16::try_from(status.port).unwrap_or(0),
            sent: counter(status.sent),
            conflated: counter(status.conflated),
            dropped_no_connection: counter(status.dropped_no_connection),
            dropped_pressure: counter(status.dropped_pressure),
            filtered: counter(status.filtered),
            reconnects: counter(status.reconnects),
            conflation_table_size: counter(status.conflation_table_size),
        }
    }
}

/// The kind of a part of a writer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PartKind {
    /// A tape.
    Tape,
    /// A network part that connects to its peer (`host:port`).
    Connect,
    /// A network part that listens for its peer (`:port`).
    Listen,
    /// Another code of the SDK.
    Other(i32),
}

/// The state of a part of a writer. A network part drops the records in every state but
/// [`Streaming`](Self::Streaming).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PartState {
    /// No connection: the part tries to connect again after a delay from 0.5 to 10 seconds, or waits for a peer.
    NoConnection,
    /// The connection is up, and the part waits for the description of the peer.
    Handshake,
    /// The peer accepts data, and the records go to it.
    Streaming,
    /// The last peer does not receive data, so the part closed the connection and waits for the next attempt or peer.
    PeerRejects,
    /// The state of a tape, always.
    Open,
    /// Another code of the SDK.
    Other(i32),
}

/// A scheme built at run time: records and fields for a writer ([`QtpWriter::open_with_scheme`]) other than those of
/// the default dxFeed scheme, as a QD with other `dxscheme.` properties or a scheme of its own has them.
///
/// ```no_run
/// use dxfeed_graal::event::EventFlags;
/// use dxfeed_graal::qtp::{QtpScheme, QtpWriter, SerialType};
///
/// let mut scheme = QtpScheme::new()?;
/// let level = scheme.add_record("Level", 0, false)?;
/// // A 64-bit field takes two int fields of QD, the second one void.
/// scheme.add_field(level, "Price", SerialType::WideDecimal)?;
/// scheme.add_field(level, "VoidPrice", SerialType::Void)?;
/// scheme.add_field(level, "Count", SerialType::CompactInt)?;
/// let mut writer = QtpWriter::open_with_scheme("levels.qds", &scheme)?;
/// let fields = writer.find_fields(level, &["Price", "Count"])?;
/// writer.write_record(level, "AAPL", EventFlags::empty(), 0, |writer| {
///     writer.set_double(fields[0], 189.5)?;
///     writer.set_int(fields[1], 3)
/// })?;
/// writer.close()?;
/// # Ok::<(), dxfeed_graal::Error>(())
/// ```
pub struct QtpScheme {
    handle: NonNull<sys::dxfg_v4_qtp_scheme_t>,
}

// SAFETY: the SDK allows a scheme to be used by one thread at a time: the type is not `Sync`.
unsafe impl Send for QtpScheme {}

impl fmt::Debug for QtpScheme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtpScheme").field("handle", &self.handle).finish()
    }
}

impl QtpScheme {
    /// Creates a scheme without records.
    pub fn new() -> Result<QtpScheme> {
        let mut handle = ptr::null_mut();
        // SAFETY: the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_scheme_new(&mut handle) };
        match NonNull::new(handle) {
            Some(handle) if result == 0 => Ok(QtpScheme { handle }),
            _ => Err(Error::Qtp(QtpError::new(
                QtpErrorCode::OutOfMemory,
                "no memory for a scheme".to_owned(),
            ))),
        }
    }

    /// Adds a record without fields to the end of the scheme.
    ///
    /// The name is 1 to 256 printable ASCII characters. `qd_id` is the identifier of the record in QD
    /// (`DataRecord.getId()`), which a tape writes, 0 or more. `has_time` tells that the record has a time
    /// (`DataRecord.hasTime()`): its first two int fields, or its first 64-bit field.
    ///
    /// A wrong name or a negative identifier, and a name or an identifier that the scheme has already are errors
    /// ([`QtpErrorCode::Scheme`]), which leave the scheme as it is.
    pub fn add_record(&mut self, name: &str, qd_id: i32, has_time: bool) -> Result<QtpRecord> {
        let name = c_string(name, "the name of the record")?;
        let mut record = 0;
        call_with_message(QtpErrorCode::Scheme, |message, size| {
            // SAFETY: the handle is live; the pointers are valid for the call, and the buffer has the size passed.
            unsafe {
                sys::dxfg_v4_qtp_scheme_add_record(
                    self.handle.as_ptr(),
                    name.as_ptr(),
                    qd_id,
                    has_time.into(),
                    message,
                    size,
                    &mut record,
                )
            }
        })?;
        Ok(QtpRecord(record))
    }

    /// Adds a field to the end of a record of the scheme.
    ///
    /// The fields go as the record of QD has them: every int field (`DataRecord.getIntField()`), then the object fields
    /// ([`UtfCharArray`](SerialType::UtfCharArray) and [`SerialObject`](SerialType::SerialObject)). A 64-bit field
    /// ([`Long`](SerialType::Long), [`WideDecimal`](SerialType::WideDecimal) or [`TimeMillis`](SerialType::TimeMillis))
    /// is followed by a [`Void`](SerialType::Void) field for its second half. The void fields have no bytes in a tape,
    /// and a writer does not number them.
    ///
    /// The name is 1 to 256 printable ASCII characters, other than `EventSymbol`. A wrong name, a name that the record
    /// has already, a wrong order and [`SerialType::Other`] are errors ([`QtpErrorCode::Scheme`]), which leave the
    /// scheme as it is.
    pub fn add_field(&mut self, record: QtpRecord, name: &str, serial_type: SerialType) -> Result<()> {
        let name = c_string(name, "the name of the field")?;
        call_with_message(QtpErrorCode::Scheme, |message, size| {
            // SAFETY: the handle is live; the pointers are valid for the call, and the buffer has the size passed.
            unsafe {
                sys::dxfg_v4_qtp_scheme_add_field(
                    self.handle.as_ptr(),
                    record.0,
                    name.as_ptr(),
                    serial_type.id(),
                    message,
                    size,
                )
            }
        })
    }
}

impl Drop for QtpScheme {
    fn drop(&mut self) {
        // SAFETY: the handle is live and not used after this; the writers have copies of the scheme.
        unsafe { sys::dxfg_v4_qtp_scheme_release(self.handle.as_ptr()) };
    }
}

/// A writer of QD records to tapes and to peers over the network.
///
/// It is opened with an address ([`open`](Self::open)), writes records and batches, and is closed with
/// [`close`](Self::close), which reports the last error of a file. Dropping the writer closes it too, but an error
/// of that close is lost.
///
/// A call that fails inside a record (between [`begin_record`](Self::begin_record) and
/// [`end_record`](Self::end_record)) makes the record fail at its end: [`end_record`](Self::end_record) returns the
/// first error of the record and does not write it, and the writer goes on with the next record. So call
/// [`end_record`](Self::end_record) after a failed setter too: a record stays open until then.
/// [`write_record`](Self::write_record) does so by itself. An error of the file
/// ([`QtpErrorCode::Io`]) is sticky: every later call returns it.
///
/// Each tape is written on a thread of its own through two buffers, and a call waits only when both are full. A network
/// part has threads of its own too, and it never makes a call wait or fail: it drops and counts the records that it
/// cannot send ([`part_status`](Self::part_status)).
///
/// It is [`Send`]: one thread at a time uses it.
pub struct QtpWriter {
    handle: NonNull<sys::dxfg_v4_qtp_writer_t>,
    /// The buffers of [`write_batch`](Self::write_batch), kept between the calls; empty outside them.
    records: Vec<sys::dxfg_v4_qtp_record_t>,
    values: Vec<sys::dxfg_v4_qtp_value_t>,
    codes: Vec<i32>,
}

// SAFETY: the SDK allows a writer to be used by one thread at a time, which holds as the type is not `Sync`; the
// buffers hold no pointers outside a call.
unsafe impl Send for QtpWriter {}

impl fmt::Debug for QtpWriter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QtpWriter").field("handle", &self.handle).finish()
    }
}

impl QtpWriter {
    /// Opens a writer: creates or truncates the files of its tapes and opens its network parts.
    ///
    /// The address has one part, such as `quotes.qds[format=text]`, or several, each in parentheses:
    /// `(tape:quotes.qds)(hub.example.com:7400)`. In a list of parts a backslash escapes the next character, so write a
    /// Windows path there with `/`.
    ///
    /// # Tapes
    ///
    /// A tape is an optional `tape:` prefix, the name of the file, whose directory must exist, and the options in
    /// square brackets:
    /// - `format`: `binary` (the default), `text`, `csv` or `blob:<record>:<symbol>`. QD cannot read back a line of a
    ///   text tape with a symbol or a string that ends in a backslash;
    /// - `time`: `message` (heartbeats, the default of the binary format), `none`, `field` (the fields `EventTime`
    ///   and `EventSequence` in front of the fields of each record, the default of the text format), or `long` or
    ///   `text` (a time file next to the tape). Either all the tapes of a writer have `field` or none;
    /// - `saveAs`: the message type of the tape, `raw_data` (the default), `ticker_data`, `stream_data`,
    ///   `history_data` or another type of QD;
    /// - `opt`: `hs` (the default: the event flags are written) or empty;
    /// - `compression`: `none`, `gzip` or `zip`, the last two also with a level from 0 to 9, as in `gzip[level=1]`;
    ///   without it the extension `.gz` or `.zip` compresses the tape;
    /// - `split`: a file for each period of the times of the records, such as `1h`: the name of the file has the marker
    ///   `~` for the time of each file, as in `quotes-~.qds[split=1h]`;
    /// - `storageTime` and `storageSize`, with `split`: the age, such as `7d`, and the total size, such as `10G`, of
    ///   the files to keep; older files of the tape are deleted;
    /// - `tmpDir`: a directory for the files while they are written; each moves to its place when it is closed;
    /// - `dxscheme.bat`: `seconds` (the default) or `millis`, the precision of the Bid and Ask times. With `millis`,
    ///   `BidTime` and `AskTime` are [`SerialType::TimeMillis`], set with [`set_long`](Self::set_long), as
    ///   [`fields`](Self::fields) tells; [`QtpRecord::fields`] gives their type in the default scheme.
    ///
    /// # Network parts
    ///
    /// A part `host:port` connects to a peer and reconnects after a failure, and a part `:port` listens for one (`:0`
    /// takes a free port, see [`PartStatus::port`]). A file with such a name needs the prefix `tape:`. The peer is a QD
    /// hub that accepts data from its publishers, or a dxFeed endpoint of the role
    /// [`Feed`](crate::Role::Feed). A part has one peer at a time and sends it the records that it has subscribed to;
    /// a new subscription gets no snapshot, and the records written without a peer are dropped. The options are
    /// `bufferSize`, from `64Ki` to `1Gi` (the default is 4 MiB), and `dxscheme.bat`.
    ///
    /// The connection has no encryption and no login, and a listening part accepts any peer that reaches its port.
    ///
    /// # Errors
    ///
    /// Another option or value, a file that cannot be created and a port that cannot be opened are errors
    /// ([`QtpErrorCode::Open`]); a file of a split tape that cannot be created is a later [`QtpErrorCode::Io`]. A peer
    /// that is absent is not an error. An address with a NUL byte is [`Error::InvalidArgument`].
    pub fn open(address: &str) -> Result<QtpWriter> {
        let address = c_string(address, "the address")?;
        Self::open_native(|message, size, handle| {
            // SAFETY: the pointers are valid for the call, and the buffer has the size passed.
            unsafe { sys::dxfg_v4_qtp_writer_open(address.as_ptr(), message, size, handle) }
        })
    }

    /// Opens a writer of the records and fields of `scheme` instead of those of the default scheme, as
    /// [`open`](Self::open) opens one; the option `dxscheme.bat` is an error here.
    ///
    /// The writer copies the scheme. A scheme without records is an error ([`QtpErrorCode::Open`]), and so is a record
    /// with a time that does not have the fields for it.
    pub fn open_with_scheme(address: &str, scheme: &QtpScheme) -> Result<QtpWriter> {
        let address = c_string(address, "the address")?;
        Self::open_native(|message, size, handle| {
            // SAFETY: the scheme is live; the pointers are valid for the call, and the buffer has the size passed.
            unsafe {
                sys::dxfg_v4_qtp_writer_open_with_scheme(
                    address.as_ptr(),
                    scheme.handle.as_ptr(),
                    message,
                    size,
                    handle,
                )
            }
        })
    }

    fn open_native(
        open: impl FnOnce(*mut c_char, i32, *mut *mut sys::dxfg_v4_qtp_writer_t) -> i32,
    ) -> Result<QtpWriter> {
        let mut handle = ptr::null_mut();
        call_with_message(QtpErrorCode::Open, |message, size| open(message, size, &mut handle))?;
        let handle = NonNull::new(handle)
            .ok_or_else(|| Error::Qtp(QtpError::new(QtpErrorCode::Open, "the SDK gave no writer".to_owned())))?;
        Ok(QtpWriter {
            handle,
            records: Vec::new(),
            values: Vec::new(),
            codes: Vec::new(),
        })
    }

    /// The number of the parts of the address.
    pub fn part_count(&self) -> usize {
        let mut count = 0;
        // SAFETY: the handle is live; the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_writer_get_part_count(self.handle.as_ptr(), &mut count) };
        if result == 0 { count.max(0) as usize } else { 0 }
    }

    /// The state and the counters of a part, numbered from 0 in the order of the address, also after
    /// [`close`](Self::close). A part out of range is [`Error::InvalidArgument`].
    pub fn part_status(&self, part: usize) -> Result<PartStatus> {
        let mut status = sys::dxfg_v4_qtp_part_status_t::default();
        // SAFETY: the handle is live; the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_writer_get_part_status(self.handle.as_ptr(), c_int(part), &mut status) };
        if result == 0 {
            Ok(PartStatus::from_native(&status))
        } else {
            Err(no_part(part))
        }
    }

    /// The last error of the connection or the port of a network part, for a diagnosis: a refused connection, a host
    /// that is not found, a peer that went silent; `None` without one and for a tape. Such errors do not fail the calls
    /// of the writer. A part out of range is [`Error::InvalidArgument`].
    pub fn part_error(&self, part: usize) -> Result<Option<String>> {
        let mut message = vec![0u8; MESSAGE_SIZE];
        // SAFETY: the handle is live; the buffer has the size passed.
        let result = unsafe {
            sys::dxfg_v4_qtp_writer_get_part_error(
                self.handle.as_ptr(),
                c_int(part),
                message.as_mut_ptr().cast(),
                MESSAGE_SIZE as i32,
            )
        };
        if result != 0 {
            return Err(no_part(part));
        }
        Ok(Some(buffer_message(&message)).filter(|message| !message.is_empty()))
    }

    /// The error of the last failed call of the writer, `None` when no call failed. A call that succeeds does not
    /// clear it; an error of a file stays until the writer is dropped.
    pub fn last_error(&self) -> Option<QtpError> {
        let (code, message) = self.get_error();
        code.map(|code| QtpError::new(code, message))
    }

    fn get_error(&self) -> (Option<QtpErrorCode>, String) {
        let mut message = vec![0u8; MESSAGE_SIZE];
        let mut code = 0;
        // SAFETY: the handle is live; the pointers are valid for the call, and the buffer has the size passed.
        let result = unsafe {
            sys::dxfg_v4_qtp_writer_get_error(
                self.handle.as_ptr(),
                message.as_mut_ptr().cast(),
                MESSAGE_SIZE as i32,
                &mut code,
            )
        };
        if result != 0 {
            return (
                Some(QtpErrorCode::Other(code)),
                "the error of the writer is lost".to_owned(),
            );
        }
        (QtpErrorCode::from_code(code), buffer_message(&message))
    }

    /// The error of a call that just failed.
    fn error(&self) -> QtpError {
        let (code, message) = self.get_error();
        // The SDK keeps an error for every failed call; a missing one is reported as an error all the same.
        QtpError::new(code.unwrap_or(QtpErrorCode::Other(0)), message)
    }

    fn check(&self, result: i32) -> Result<()> {
        if result == 0 {
            Ok(())
        } else {
            Err(Error::Qtp(self.error()))
        }
    }

    /// Finds a record of the scheme of this writer by its name. A writer of the default scheme has the records of
    /// [`QtpRecord::find`].
    pub fn find_record(&self, name: &str) -> Result<QtpRecord> {
        let name = c_string(name, "the name of the record")?;
        let mut record = 0;
        // SAFETY: the handle is live; the pointers are valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_writer_find_record(self.handle.as_ptr(), name.as_ptr(), &mut record) };
        self.check(result)?;
        Ok(QtpRecord(record))
    }

    /// All the records of the scheme of this writer, in its order.
    pub fn records(&self) -> impl ExactSizeIterator<Item = QtpRecord> + use<> {
        let mut count = 0;
        // SAFETY: the handle is live; the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_writer_get_record_count(self.handle.as_ptr(), &mut count) };
        let count = if result == 0 { count.max(0) } else { 0 };
        (0..count).map(QtpRecord)
    }

    /// The name of a record in the scheme of this writer.
    pub fn record_name(&self, record: QtpRecord) -> Result<&str> {
        let mut name = ptr::null();
        // SAFETY: the handle is live; the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_writer_get_record_name(self.handle.as_ptr(), record.0, &mut name) };
        self.check(result)?;
        // SAFETY: the call succeeded.
        Ok(unsafe { self.string(name) })
    }

    /// The fields of a record as the setters of this writer number them, from 0, with the serial types that the writer
    /// writes.
    pub fn fields(&self, record: QtpRecord) -> Result<Vec<QtpField<'_>>> {
        let mut count = 0;
        // SAFETY: the handle is live; the pointer is valid for the call.
        let result = unsafe { sys::dxfg_v4_qtp_writer_get_field_count(self.handle.as_ptr(), record.0, &mut count) };
        self.check(result)?;
        (0..count)
            .map(|field| {
                let mut name = ptr::null();
                // SAFETY: the handle is live; the pointer is valid for the call.
                let result =
                    unsafe { sys::dxfg_v4_qtp_writer_get_field_name(self.handle.as_ptr(), record.0, field, &mut name) };
                self.check(result)?;
                let mut serial_type = 0;
                // SAFETY: as above.
                let result = unsafe {
                    sys::dxfg_v4_qtp_writer_get_field_serial_type(
                        self.handle.as_ptr(),
                        record.0,
                        field,
                        &mut serial_type,
                    )
                };
                self.check(result)?;
                Ok(QtpField {
                    // SAFETY: the call that gave the name succeeded.
                    name: unsafe { self.string(name) },
                    serial_type: SerialType::from_id(serial_type),
                })
            })
            .collect()
    }

    /// A string of the writer.
    ///
    /// # Safety
    /// `s` is NULL or a NUL-terminated string that a function of this writer returned, valid until its release.
    unsafe fn string(&self, s: *const c_char) -> &str {
        if s.is_null() {
            return "";
        }
        // SAFETY: by the contract; the result borrows the writer, which is released on its drop.
        unsafe { CStr::from_ptr(s) }.to_str().unwrap_or("")
    }

    /// Finds a field of a record by its name, as the setters of this writer number it.
    ///
    /// The fields are those of the scheme in their order, except with `time=field`: then `EventTime` (0) and
    /// `EventSequence` (1) come first and the other fields follow from 2.
    pub fn find_field(&self, record: QtpRecord, name: &str) -> Result<usize> {
        let name = c_string(name, "the name of the field")?;
        let mut field = 0;
        // SAFETY: the handle is live; the pointers are valid for the call.
        let result =
            unsafe { sys::dxfg_v4_qtp_writer_find_field(self.handle.as_ptr(), record.0, name.as_ptr(), &mut field) };
        self.check(result)?;
        Ok(field as usize)
    }

    /// Finds several fields of a record by their names, as [`find_field`](Self::find_field) finds each of them; the
    /// error names the first name that is not a field. It can be called with a record open, which it leaves as it is.
    pub fn find_fields(&self, record: QtpRecord, names: &[&str]) -> Result<Vec<usize>> {
        let names = names
            .iter()
            .map(|name| c_string(name, "the name of the field"))
            .collect::<Result<Vec<_>>>()?;
        let pointers: Vec<*const c_char> = names.iter().map(|name| name.as_ptr()).collect();
        let count = list_size(names.len(), "fields")?;
        let mut fields = vec![-1; names.len()];
        // SAFETY: the handle is live; the arrays have `count` elements and live through the call.
        let result = unsafe {
            sys::dxfg_v4_qtp_writer_find_fields(
                self.handle.as_ptr(),
                record.0,
                pointers.as_ptr(),
                count,
                fields.as_mut_ptr(),
            )
        };
        self.check(result)?;
        Ok(fields.into_iter().map(|field| field as usize).collect())
    }

    /// Opens a record: its fields start as 0 (the null string for the strings) until they are set.
    ///
    /// The event flags that a part does not carry are dropped, as in QD: all of them with an empty `opt`, all but
    /// `TX_PENDING`, `REMOVE_EVENT`, `SNAPSHOT_BEGIN`, `SNAPSHOT_END`, `SNAPSHOT_SNIP` and `SNAPSHOT_MODE` with
    /// `opt=hs`. A record with `REMOVE_EVENT` keeps only its time in the tape.
    ///
    /// `time_millis` is the time of the event in milliseconds since the epoch, 0 for none. With `time=message` the
    /// heartbeats of the tape carry it (the wall clock until a record has a time); with `time=field` it sets the fields
    /// `EventTime` and `EventSequence`.
    ///
    /// With a record already open, the call fails and that record fails at its end.
    pub fn begin_record(
        &mut self,
        record: QtpRecord,
        symbol: &str,
        event_flags: EventFlags,
        time_millis: i64,
    ) -> Result<()> {
        // SAFETY: the handle is live; the symbol has the length passed (a non-NULL pointer even when empty).
        let result = unsafe {
            sys::dxfg_v4_qtp_writer_begin_record(
                self.handle.as_ptr(),
                record.0,
                symbol.as_ptr().cast(),
                c_int(symbol.len()),
                event_flags.bits(),
                time_millis,
            )
        };
        self.check(result)
    }

    /// Sets a field of the open record from an int: a field of the serial types `COMPACT_INT`, `DECIMAL` (its raw
    /// value), `TIME_SECONDS`, `SEQUENCE`, `DATE` and `SHORT_STRING` (its code), or a `UTF_CHAR` field (a code point).
    ///
    /// The writer does not convert between the serial types: a field of another type fails the record.
    pub fn set_int(&mut self, field: usize, value: i32) -> Result<()> {
        // SAFETY: the handle is live.
        let result = unsafe { sys::dxfg_v4_qtp_writer_set_int(self.handle.as_ptr(), c_int(field), value) };
        self.check(result)
    }

    /// Sets a field of the open record from a long: a field of the serial types `LONG`, `TIME_MILLIS` and
    /// `WIDE_DECIMAL` (its raw value).
    pub fn set_long(&mut self, field: usize, value: i64) -> Result<()> {
        // SAFETY: the handle is live.
        let result = unsafe { sys::dxfg_v4_qtp_writer_set_long(self.handle.as_ptr(), c_int(field), value) };
        self.check(result)
    }

    /// Sets a `WIDE_DECIMAL` field of the open record (e.g. `BidPrice`) from its raw value, the `long` of QD's
    /// `WideDecimal`.
    pub fn set_wide_decimal(&mut self, field: usize, raw: i64) -> Result<()> {
        // SAFETY: the handle is live.
        let result = unsafe { sys::dxfg_v4_qtp_writer_set_wide_decimal(self.handle.as_ptr(), c_int(field), raw) };
        self.check(result)
    }

    /// Sets a decimal field of the open record from a double, rounded as QD rounds it: a `WIDE_DECIMAL` field gets
    /// `WideDecimal.composeWide`, a `DECIMAL` field gets `Decimal.compose`, NaN and the infinities included.
    pub fn set_double(&mut self, field: usize, value: f64) -> Result<()> {
        // SAFETY: the handle is live.
        let result = unsafe { sys::dxfg_v4_qtp_writer_set_double(self.handle.as_ptr(), c_int(field), value) };
        self.check(result)
    }

    /// Sets a string field of the open record: a `UTF_CHAR_ARRAY` field (any string), a `UTF_CHAR` field (one char, or
    /// the empty string for 0) or a `SHORT_STRING` field (up to 4 chars from U+0000 to U+00FF, the U+0000 chars
    /// skipped).
    ///
    /// `None` is the null string of QD for a `UTF_CHAR_ARRAY` field, the value of a field that is not set, and the
    /// empty string for the others.
    pub fn set_string(&mut self, field: usize, value: Option<&str>) -> Result<()> {
        let (pointer, length) = match value {
            // A non-NULL pointer even for an empty string: NULL is the null string.
            Some(value) => (value.as_ptr().cast::<c_char>(), c_int(value.len())),
            None => (ptr::null(), 0),
        };
        // SAFETY: the handle is live; the string has the length passed.
        let result = unsafe { sys::dxfg_v4_qtp_writer_set_string(self.handle.as_ptr(), c_int(field), pointer, length) };
        self.check(result)
    }

    /// Sets a `SERIAL_OBJECT` field of the open record (the field `Message` of the record `Message`, `Configuration` of
    /// `Configuration`) from the bytes of the object in the Java serialization, which the writer does not check. `None`
    /// is the null object, the value of a field that is not set.
    pub fn set_bytes(&mut self, field: usize, value: Option<&[u8]>) -> Result<()> {
        let (pointer, size) = match value {
            // A non-NULL pointer even for an empty slice: NULL is the null object.
            Some(value) => (value.as_ptr().cast(), c_int(value.len())),
            None => (ptr::null(), 0),
        };
        // SAFETY: the handle is live; the bytes have the size passed.
        let result = unsafe { sys::dxfg_v4_qtp_writer_set_bytes(self.handle.as_ptr(), c_int(field), pointer, size) };
        self.check(result)
    }

    /// Ends the open record and writes it, or, when a call inside it failed, drops it and returns the first of those
    /// errors. Either way no record is open after the call.
    pub fn end_record(&mut self) -> Result<()> {
        // SAFETY: the handle is live.
        let result = unsafe { sys::dxfg_v4_qtp_writer_end_record(self.handle.as_ptr()) };
        self.check(result)
    }

    /// Writes a record: [`begin_record`](Self::begin_record), `set` for its fields, then
    /// [`end_record`](Self::end_record) even when `set` fails, so no record stays open after the call.
    ///
    /// The error is that of `set` when it fails, else that of the record.
    ///
    /// ```no_run
    /// # use dxfeed_graal::event::EventFlags;
    /// # use dxfeed_graal::qtp::{QtpRecord, QtpWriter};
    /// # fn main() -> dxfeed_graal::Result<()> {
    /// let quote = QtpRecord::find("Quote").expect("the scheme has the record Quote");
    /// let mut writer = QtpWriter::open("quotes.qds")?;
    /// let bid_price = writer.find_field(quote, "BidPrice")?;
    /// writer.write_record(quote, "AAPL", EventFlags::empty(), 0, |writer| writer.set_double(bid_price, 150.5))?;
    /// writer.close()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn write_record(
        &mut self,
        record: QtpRecord,
        symbol: &str,
        event_flags: EventFlags,
        time_millis: i64,
        set: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        self.begin_record(record, symbol, event_flags, time_millis)?;
        let set_result = set(self);
        let end_result = self.end_record();
        set_result.and(end_result)
    }

    /// Ends a batch of records, as the end of one `publish_events` call in QD: the heartbeats and the messages of the
    /// tape follow the batches, so the same records in the same batches make the same tape. A batch also ends by
    /// itself once a message of the tape has 8000 bytes; a batch without records writes nothing.
    pub fn end_batch(&mut self) -> Result<()> {
        // SAFETY: the handle is live.
        let result = unsafe { sys::dxfg_v4_qtp_writer_end_batch(self.handle.as_ptr()) };
        self.check(result)
    }

    /// Writes a batch of records and ends the batch, the same as [`begin_record`](Self::begin_record), a setter for
    /// each value and [`end_record`](Self::end_record) for each record, then [`end_batch`](Self::end_batch).
    ///
    /// A record that fails is not written and the next ones are. The error then has the outcome of each record
    /// ([`QtpError::record_errors`]); its kind and message are those of the first record that failed, of the call as
    /// a whole (a record open, a closed writer) or of the file.
    pub fn write_batch(&mut self, records: &[BatchRecord<'_>]) -> Result<()> {
        let count = list_size(records.len(), "records")?;
        self.values.clear();
        self.values.extend(
            records
                .iter()
                .flat_map(|record| record.values)
                .map(|value| match *value {
                    QtpValue::Number(number) => sys::dxfg_v4_qtp_value_t {
                        value: number,
                        string: ptr::null(),
                    },
                    // A non-NULL pointer even for an empty string: NULL is the null string. The length is checked by
                    // the SDK.
                    QtpValue::String(string) => sys::dxfg_v4_qtp_value_t {
                        value: string.len() as i64,
                        string: string.as_ptr().cast(),
                    },
                    QtpValue::Bytes(bytes) => sys::dxfg_v4_qtp_value_t {
                        value: bytes.len() as i64,
                        string: bytes.as_ptr().cast(),
                    },
                    QtpValue::Null => sys::dxfg_v4_qtp_value_t {
                        value: 0,
                        string: ptr::null(),
                    },
                }),
        );
        self.records.clear();
        let mut offset = 0;
        for record in records {
            let value_count = record.values.len();
            self.records.push(sys::dxfg_v4_qtp_record_t {
                struct_size: mem::size_of::<sys::dxfg_v4_qtp_record_t>() as i32,
                record: record.record.0,
                symbol: record.symbol.as_ptr().cast(),
                symbol_length: c_int(record.symbol.len()),
                event_flags: record.event_flags.bits(),
                time_millis: record.time_millis,
                instrument_id: 0,
                flags: 0,
                value_count: c_int(value_count),
                values: if value_count == 0 {
                    ptr::null()
                } else {
                    // `values` does not grow any more, so the pointer stays valid through the call.
                    self.values[offset..].as_ptr()
                },
            });
            offset += value_count;
        }
        self.codes.clear();
        self.codes.resize(records.len(), 0);
        let mut failed = 0;
        // SAFETY: the handle is live; the records, their values, symbols and strings live through the call, and the
        // codes have `count` elements.
        let result = unsafe {
            sys::dxfg_v4_qtp_writer_write_batch(
                self.handle.as_ptr(),
                if records.is_empty() {
                    ptr::null()
                } else {
                    self.records.as_ptr()
                },
                count,
                self.codes.as_mut_ptr(),
                &mut failed,
            )
        };
        // Drop the pointers into the records of the caller.
        self.records.clear();
        self.values.clear();
        if result == 0 {
            return Ok(());
        }
        let mut error = self.error();
        error.record_errors = self.codes.iter().map(|&code| QtpErrorCode::from_code(code)).collect();
        Err(Error::Qtp(error))
    }

    /// Closes the writer: ends the batch, writes what is not written yet and the ends of the tapes, closes their files,
    /// and gives the network parts at most a second to send what they hold.
    ///
    /// An open record is not written ([`CloseOutcome::RecordDiscarded`]). The error is that of a file, now or
    /// before; a network part does not fail the close. A closed writer fails the calls that write;
    /// [`find_field`](Self::find_field), [`find_fields`](Self::find_fields) and [`last_error`](Self::last_error) still
    /// work, and a second close returns the outcome of the first one.
    pub fn close(&mut self) -> Result<CloseOutcome> {
        // SAFETY: the handle is live.
        let result = unsafe { sys::dxfg_v4_qtp_writer_close(self.handle.as_ptr()) };
        match result {
            0 => Ok(CloseOutcome::Written),
            r if r == sys::DXFG_V4_QTP_RECORD_DISCARDED as i32 => Ok(CloseOutcome::RecordDiscarded),
            _ => Err(Error::Qtp(self.error())),
        }
    }
}

impl Drop for QtpWriter {
    fn drop(&mut self) {
        // SAFETY: the handle is live and not used after this; the release closes an open writer.
        unsafe { sys::dxfg_v4_qtp_writer_release(self.handle.as_ptr()) };
    }
}

/// The NUL-terminated message in a buffer of the SDK.
fn buffer_message(buffer: &[u8]) -> String {
    CStr::from_bytes_until_nul(buffer)
        .map(|message| message.to_string_lossy().into_owned())
        .unwrap_or_default()
}
