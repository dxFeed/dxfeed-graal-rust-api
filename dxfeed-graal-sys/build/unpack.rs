//! Unpacking of the SDK archive within limits of its entries and size. Needs the zip crate of the `download` feature, so
//! `tests/unpack.rs` tests it with that feature, with small limits.

use std::error::Error;
use std::fs;
use std::path::Path;

use crate::checks;

/// Unpacks the zip archive `zip_file` into `dir`. Fails on an archive of more than `max_entries` entries, before
/// writing anything, and on one whose files unpack to more than `max_bytes` in all.
pub fn unpack(zip_file: &Path, dir: &Path, max_entries: usize, max_bytes: u64) -> Result<(), Box<dyn Error>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(zip_file)?)?;
    checks::check_entry_count(zip.len(), max_entries)?;
    let mut budget = checks::Budget::new(max_bytes);
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        // enclosed_name() rejects absolute paths and `..`, so nothing lands outside `dir`.
        let Some(relative) = entry.enclosed_name() else {
            return Err(format!("unsafe path {:?} in the archive", entry.name()).into());
        };
        let path = dir.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&path)?;
        } else {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            budget.copy(&mut entry, &mut fs::File::create(&path)?)?;
        }
    }
    Ok(())
}
