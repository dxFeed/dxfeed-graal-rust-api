//! Tests the checks of the SDK archive in the build script: the digest override and the limits of the unpacking.

#[path = "../build/checks.rs"]
mod checks;

use checks::{Budget, MAX_ENTRIES, MAX_UNPACKED_BYTES, check_entry_count, expected_digest};

const PINNED: &str = "3b91aaa3f4067c4aabb3f7f2fe8123ded43bf67c10d6364226acbcd7b713fba9";

/// A release archive has about 120 entries and unpacks to about 70 MB; the limits leave ten times as much. The check is
/// in a test function, since Rust 1.88 does not count a use in a `const _` item and warns that the limits are unused.
#[test]
fn the_limits_leave_ten_times_a_release_archive() {
    const { assert!(MAX_ENTRIES >= 10 * 120 && MAX_UNPACKED_BYTES >= 10 * 70 * 1000 * 1000) }
}

#[test]
fn the_pinned_digest_holds_unless_the_override_is_set() {
    assert_eq!(expected_digest(None, PINNED).unwrap(), PINNED);
    assert_eq!(expected_digest(Some(""), PINNED).unwrap(), PINNED);
    assert_eq!(expected_digest(Some("  "), PINNED).unwrap(), PINNED);
}

#[test]
fn the_override_replaces_the_pinned_digest_in_lower_case() {
    let other = "0123456789ABCDEF0123456789abcdef0123456789ABCDEF0123456789abcdef";
    assert_eq!(
        expected_digest(Some(other), PINNED).unwrap(),
        other.to_ascii_lowercase()
    );
    assert_eq!(
        expected_digest(Some(&format!(" {other}\n")), PINNED).unwrap(),
        other.to_ascii_lowercase()
    );
}

#[test]
fn an_override_that_is_not_a_digest_fails() {
    for value in [
        "0",
        &PINNED[1..],
        &format!("{PINNED}0"),
        "g123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        "sha256:3b91aaa3f4067c4aabb3f7f2fe8123ded43bf67c10d6364226acbcd7b713",
    ] {
        let error = expected_digest(Some(value), PINNED).unwrap_err();
        assert!(error.contains("64 hex digits"), "{value}: {error}");
    }
}

#[test]
fn the_entry_count_is_capped() {
    assert!(check_entry_count(0, 3).is_ok());
    assert!(check_entry_count(3, 3).is_ok());
    let error = check_entry_count(4, 3).unwrap_err();
    assert!(error.contains("4 entries, more than 3"), "{error}");
}

#[test]
fn copies_take_the_bytes_off_the_budget() {
    let mut budget = Budget::new(10);
    let mut out = Vec::new();
    budget.copy(&b"abcd"[..], &mut out).unwrap();
    budget.copy(&b"efghij"[..], &mut out).unwrap();
    assert_eq!(out, b"abcdefghij");
    budget.copy(&b""[..], &mut out).unwrap();
    assert!(budget.copy(&b"k"[..], &mut out).is_err());
}

#[test]
fn a_copy_over_the_budget_fails_after_at_most_one_byte_more() {
    let mut budget = Budget::new(3);
    let mut out = Vec::new();
    let error = budget.copy(&b"abcdefgh"[..], &mut out).unwrap_err();
    assert!(error.to_string().contains("more than 3 bytes"), "{error}");
    assert_eq!(out, b"abcd");
}

#[test]
fn the_size_cap_reads_no_further_than_it_needs() {
    // An endless entry, as a zip bomb unpacks, stops at the budget.
    let mut budget = Budget::new(1 << 20);
    assert!(budget.copy(std::io::repeat(0), &mut std::io::sink()).is_err());
}
