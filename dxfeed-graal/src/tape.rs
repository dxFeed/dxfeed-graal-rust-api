//! The former names of the module [`qtp`](crate::qtp), kept for one release.

pub use crate::qtp::{
    BatchRecord, CloseOutcome, QtpError as TapeError, QtpErrorCode as TapeErrorCode, QtpRecord as TapeRecord,
    QtpValue as TapeValue, QtpWriter as TapeWriter, SerialType, is_available, qd_version,
};

/// The former name of [`QtpField`](crate::qtp::QtpField).
pub type TapeField = crate::qtp::QtpField<'static>;
