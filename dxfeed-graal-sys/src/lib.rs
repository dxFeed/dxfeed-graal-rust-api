//! Raw FFI bindings to the dxFeed Graal Native SDK C API (`dxfg_v4_` functions).
//!
//! The bindings are generated from the headers of SDK [`SDK_VERSION`] and committed, so building this crate needs
//! neither libclang nor the headers. Every function follows the SDK conventions: it takes the calling thread's
//! `graal_isolatethread_t`, returns `0` on success and `-1` on failure, and on failure leaves a Java exception for
//! `dxfg_v4_get_and_clear_thread_exception`. Use the `dxfeed-graal` crate for a safe API.
#![allow(non_upper_case_globals, non_camel_case_types, non_snake_case)]
#![allow(clippy::all, clippy::undocumented_unsafe_blocks)]
#![allow(rustdoc::broken_intra_doc_links, rustdoc::invalid_html_tags, rustdoc::bare_urls)]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("dxfeed-graal-sys supports only 64-bit targets, as the dxFeed Graal Native SDK does");

/// The version of the dxFeed Graal Native SDK these bindings were generated from and the build script links.
pub const SDK_VERSION: &str = "3.20.0";

/// The variant of the SDK the build script links, from `DXFEED_GRAAL_SDK_VARIANT`:
///
/// - `ce`, the default: the regular archive, built by GraalVM Community Edition;
/// - `oracle`: the `-oracle` archive, built by Oracle GraalVM with `-O3`;
/// - `oracle-g1`: the `-oracle-g1` archive, the same with the G1 garbage collector;
/// - `custom`: the SDK in `DXFEED_GRAAL_SDK_DIR`, whatever its variant.
pub const SDK_VARIANT: &str = env!("DXFEED_GRAAL_SYS_SDK_VARIANT");

include!("bindings.rs");

// The SDK deprecates the functions below, so `gen-bindings` leaves them out of the bindings, and `xtask check-api`
// lets no source but these declarations name them. They stay for compatibility until the next major version.
unsafe extern "C" {
    /// Creates a new endpoint with the given role on every call, as `dxfg_v4_DXEndpoint_createWithRole` does: unlike
    /// its name says, it does not return a singleton.
    #[deprecated(note = "the SDK deprecates it: use dxfg_v4_DXEndpoint_createWithRole, which does the same")]
    pub fn dxfg_v4_DXEndpoint_getInstanceWithRole(
        thread: *mut graal_isolatethread_t,
        role: dxfg_v4_endpoint_role_t,
        endpoint: *mut *mut dxfg_v4_endpoint_t,
    ) -> i32;
}
