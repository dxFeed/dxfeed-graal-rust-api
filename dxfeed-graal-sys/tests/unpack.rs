//! Tests the unpacking of the SDK archive in the build script with small limits: the entry count is checked before
//! anything is written, and one size budget is shared by all the entries.
#![cfg(feature = "download")]

#[allow(dead_code)]
#[path = "../build/checks.rs"]
mod checks;
#[path = "../build/unpack.rs"]
mod unpack;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;

/// A fresh directory for one test.
fn test_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("unpack").join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes a zip archive of `files`, stored without compression, to `dir/archive.zip`.
fn archive(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join("archive.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, content) in files {
        zip.start_file(*name, options).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap();
    path
}

#[test]
fn an_archive_within_the_limits_unpacks() {
    let dir = test_dir("within");
    let zip_file = archive(&dir, &[("a.txt", b"abcdef"), ("lib/b.txt", b"ghijkl")]);
    let out = dir.join("out");
    unpack::unpack(&zip_file, &out, 2, 12).unwrap();
    assert_eq!(fs::read(out.join("a.txt")).unwrap(), b"abcdef");
    assert_eq!(fs::read(out.join("lib/b.txt")).unwrap(), b"ghijkl");
}

#[test]
fn an_archive_of_too_many_entries_fails_before_writing() {
    let dir = test_dir("entries");
    let zip_file = archive(&dir, &[("a.txt", b"a"), ("b.txt", b"b"), ("c.txt", b"c")]);
    let out = dir.join("out");
    let error = unpack::unpack(&zip_file, &out, 2, 1024).unwrap_err();
    assert!(error.to_string().contains("3 entries, more than 2"), "{error}");
    assert!(!out.exists());
}

#[test]
fn the_size_budget_is_shared_by_the_entries() {
    // Each entry is within the limit; together they are over it.
    let dir = test_dir("size");
    let zip_file = archive(&dir, &[("a.txt", b"abcdef"), ("b.txt", b"ghijkl")]);
    let error = unpack::unpack(&zip_file, &dir.join("out"), 2, 10).unwrap_err();
    assert!(error.to_string().contains("more than 10 bytes"), "{error}");
}
