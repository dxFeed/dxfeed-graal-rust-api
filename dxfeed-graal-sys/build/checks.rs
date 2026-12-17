//! Checks of the SDK archive: the expected digest and the limits of the unpacking. Free of archive and network crates,
//! so `tests/archive_checks.rs` can test it without the `download` feature.

use std::io::{self, Read, Write};

/// The most entries an SDK archive may have. A release archive has about 120.
pub const MAX_ENTRIES: usize = 4096;
/// The most bytes the files of an SDK archive may unpack to. A release archive unpacks to about 70 MB.
pub const MAX_UNPACKED_BYTES: u64 = 1024 * 1024 * 1024;

/// The SHA-256 the archive must have, in lower case: `pinned`, or `value` when it is set and not empty. `value` comes
/// from `DXFEED_GRAAL_SDK_SHA256` and must be 64 hex digits.
pub fn expected_digest(value: Option<&str>, pinned: &str) -> Result<String, String> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(pinned.to_owned()),
        Some(value) if value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()) => {
            Ok(value.to_ascii_lowercase())
        }
        Some(value) => Err(format!("{value:?} is not a SHA-256: 64 hex digits expected")),
    }
}

/// Fails when an archive has more than `max` entries.
pub fn check_entry_count(count: usize, max: usize) -> Result<(), String> {
    if count > max {
        return Err(format!("the archive has {count} entries, more than {max}"));
    }
    Ok(())
}

/// The bytes the files of an archive may still unpack to, shared by all its entries.
pub struct Budget {
    limit: u64,
    left: u64,
}

impl Budget {
    /// A budget of `limit` bytes in all.
    pub fn new(limit: u64) -> Self {
        Self { limit, left: limit }
    }

    /// Copies `reader` to `writer` and takes the bytes copied off the budget. Fails when `reader` has more bytes than
    /// are left, after writing no more than one byte over them: the archive unpacks to more than the limit.
    pub fn copy(&mut self, reader: impl Read, writer: &mut impl Write) -> io::Result<()> {
        let copied = io::copy(&mut reader.take(self.left.saturating_add(1)), writer)?;
        if copied > self.left {
            return Err(io::Error::other(format!(
                "the archive unpacks to more than {} bytes",
                self.limit
            )));
        }
        self.left -= copied;
        Ok(())
    }
}
