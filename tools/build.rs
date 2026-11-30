/// The variable that `dxfeed-graal-sys` fills with the root of the unpacked SDK archive (`links` of that crate).
const SDK_ROOT_VAR: &str = "DEP_DXFEEDGRAALNATIVESDK_INCLUDE_DIR";
/// The variable that points the NetTest tests at another kit directory, for example the kit of a newer specification
/// than the SDK archive has; the tests take the kit of the archive without it.
const KIT_DIR_VAR: &str = "NETTEST_KIT_DIR";

fn main() {
    // Copies the SDK library next to the executable and sets its rpath, so the tools run outside cargo.
    dxfeed_graal_build::deploy().unwrap();

    // The NetTest tests read the kit that the SDK archive ships with its documentation.
    println!("cargo::rerun-if-env-changed={SDK_ROOT_VAR}");
    println!("cargo::rerun-if-env-changed={KIT_DIR_VAR}");
    let kit = match (std::env::var_os(KIT_DIR_VAR), std::env::var_os(SDK_ROOT_VAR)) {
        // A relative path is taken from the directory of this crate, where cargo runs the build script.
        (Some(kit), _) => std::path::absolute(&kit).unwrap_or_else(|_| kit.into()),
        (None, Some(root)) => std::path::Path::new(&root)
            .join("docs")
            .join("wrapper-guide")
            .join("nettest"),
        // No SDK location, as on docs.rs: the kit tests fail with this path in their message.
        (None, None) => std::path::PathBuf::from(format!("<{SDK_ROOT_VAR} is not set>")),
    };
    println!("cargo::rustc-env=NETTEST_KIT_DIR={}", kit.display());
}
