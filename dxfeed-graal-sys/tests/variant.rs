//! The variant of the SDK that the build script links. Cargo runs the tests with the environment of the build.

#[test]
fn the_variant_is_the_one_the_build_asked_for() {
    let asked = std::env::var("DXFEED_GRAAL_SDK_VARIANT").unwrap_or_default();
    let expected = if std::env::var_os("DXFEED_GRAAL_SDK_DIR").is_some() {
        "custom"
    } else if asked.is_empty() {
        "ce"
    } else {
        &asked
    };
    assert_eq!(dxfeed_graal_sys::SDK_VARIANT, expected);
}
