//! Gets dxFeed Graal Native SDK for the target and links it.
//!
//! The SDK comes from, in order: nowhere when `DOCS_RS` is set (no link directives); the unpacked archive in
//! `DXFEED_GRAAL_SDK_DIR`, whose library is copied into `OUT_DIR`; the GitHub release archive, verified against a
//! pinned SHA-256 and unpacked into `OUT_DIR` (feature `download`). With `DXFEED_GRAAL_SDK_CACHE_DIR` the verified
//! archive is kept in that directory and reused by later builds after its digest is checked again. Linking always
//! points at `OUT_DIR`, so cargo puts the library on the loader path for `cargo run` and `cargo test`.
//!
//! `DXFEED_GRAAL_SDK_VARIANT` selects the archive to download: `ce` (the default), `oracle` or `oracle-g1`. The crate
//! sees the variant it links as `SDK_VARIANT`, `custom` for an SDK from `DXFEED_GRAAL_SDK_DIR`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(feature = "download")]
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

#[cfg(feature = "download")]
#[path = "build/retry.rs"]
mod retry;

const SDK_VERSION: &str = "3.20.0";
const LIB_NAME: &str = "DxFeedGraalNativeSdk";
const SDK_DIR_VAR: &str = "DXFEED_GRAAL_SDK_DIR";
/// The variant of the SDK archive to download; unset or empty means `ce`.
const VARIANT_VAR: &str = "DXFEED_GRAAL_SDK_VARIANT";
/// The variable through which `src/lib.rs` gets the variant it is built with.
const VARIANT_RUSTC_ENV: &str = "DXFEED_GRAAL_SYS_SDK_VARIANT";
/// An absolute directory where downloaded archives are kept across builds; unset or empty means no cache.
const CACHE_DIR_VAR: &str = "DXFEED_GRAAL_SDK_CACHE_DIR";
/// Overrides the expected archive digest; only for testing the digest check.
const SHA256_OVERRIDE_VAR: &str = "DXFEED_GRAAL_SDK_SHA256";

/// SHA-256 of every `*.h` at the SDK root (see `headers_digest`). The committed bindings were generated from these
/// headers, so an SDK with other headers must not be linked.
const HEADERS_SHA256: &str = "3b96ff29e90a569fc5be92880a1ee532675a6b807662c624a354c7b34c2ad285";

/// Supported targets: (`target_os`, `target_arch`, `target_env`, Rust target, archive platform).
const PLATFORMS: &[(&str, &str, &str, &str, &str)] = &[
    ("windows", "x86_64", "msvc", "x86_64-pc-windows-msvc", "amd64-windows"),
    ("linux", "x86_64", "gnu", "x86_64-unknown-linux-gnu", "amd64-linux"),
    ("linux", "aarch64", "gnu", "aarch64-unknown-linux-gnu", "aarch64-linux"),
    ("macos", "x86_64", "", "x86_64-apple-darwin", "x86_64-osx"),
    ("macos", "aarch64", "", "aarch64-apple-darwin", "aarch64-osx"),
];

/// SHA-256 of the release archives: (archive platform, variant, digest). The release has an archive of a variant for
/// the platforms listed here only.
const ARCHIVES: &[(&str, Variant, &str)] = &[
    (
        "amd64-windows",
        Variant::Ce,
        "3b91aaa3f4067c4aabb3f7f2fe8123ded43bf67c10d6364226acbcd7b713fba9",
    ),
    (
        "amd64-linux",
        Variant::Ce,
        "e25b24a8255efbbb9d5b46c7dc6fba1d53a177b353301682ad705b46ecae153a",
    ),
    (
        "aarch64-linux",
        Variant::Ce,
        "0238ccd3755509d049e5536f3e185fb98926684eab97d64e587f4dd9db40daf2",
    ),
    (
        "x86_64-osx",
        Variant::Ce,
        "0550a81d9d49696bb8c982b7416143a2dd26763fe823cf93606fb9d4776f7deb",
    ),
    (
        "aarch64-osx",
        Variant::Ce,
        "6fbf39da2eec26fe78a0e64bd048909da2137873c50ae853494e09725c4be6d2",
    ),
    (
        "amd64-windows",
        Variant::Oracle,
        "65c18a0c5580ada71588aba9243e5313de9f2e35c36cc44000a4a84d5f3afeb3",
    ),
    (
        "amd64-linux",
        Variant::Oracle,
        "a0a950f0eee5120655936543e08e4837e9124bb0739d1d9ed5a8db2cb1ea6c77",
    ),
    (
        "aarch64-linux",
        Variant::Oracle,
        "d35c1ca2b4711e5c055553d8347e1a900398564749cf467d72ad0671bcc9acfd",
    ),
    (
        "aarch64-osx",
        Variant::Oracle,
        "86adc76861ffa297efdaad6574b33062833575864ea44540b3b40f2a374a5412",
    ),
    (
        "amd64-linux",
        Variant::OracleG1,
        "ebeb22dbe077aafc82877f01a08e52ca9f163dee929fcf37ad9f363d2ce1ba1c",
    ),
    (
        "aarch64-linux",
        Variant::OracleG1,
        "ed0d7593878cc9da19b1a1967f688cc9911f2c6da0b3b0c6624808fe4881945e",
    ),
    (
        "aarch64-osx",
        Variant::OracleG1,
        "45bf99a15bcb1b7cf8b03f4f39b0b7949e1691541f36d9954b9ca28a83a782f7",
    ),
];

type Result<T> = std::result::Result<T, String>;

fn main() {
    if let Err(message) = run() {
        eprintln!("error: {message}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build");
    println!("cargo::rerun-if-env-changed=DOCS_RS");
    println!("cargo::rerun-if-env-changed={SDK_DIR_VAR}");
    println!("cargo::rerun-if-env-changed={CACHE_DIR_VAR}");
    println!("cargo::rerun-if-env-changed={SHA256_OVERRIDE_VAR}");
    println!("cargo::rerun-if-env-changed={VARIANT_VAR}");
    // The variant is set before anything else, so that `SDK_VARIANT` compiles on docs.rs too.
    let variant = Variant::from_env()?;
    let sdk_dir = env::var_os(SDK_DIR_VAR);
    let label = if sdk_dir.is_some() { "custom" } else { variant.name() };
    println!("cargo::rustc-env={VARIANT_RUSTC_ENV}={label}");
    if env::var_os("DOCS_RS").is_some() {
        return Ok(());
    }

    let target = Target::from_env()?;
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?);

    let (lib_dir, include_dir) = match sdk_dir {
        Some(dir) => {
            if variant != Variant::Ce {
                println!(
                    "cargo::warning={VARIANT_VAR}={} is ignored: {SDK_DIR_VAR} gives the SDK",
                    variant.name()
                );
            }
            let sdk = PathBuf::from(dir);
            println!("cargo::rerun-if-changed={}", sdk.display());
            check_sdk(&sdk, &target)?;
            (copy_libraries(&sdk, &target, &out_dir)?, sdk)
        }
        None => {
            let sdk = download_sdk(&Archive::new(&target, variant)?, &out_dir)?;
            check_sdk(&sdk, &target)?;
            (sdk.clone(), sdk)
        }
    };

    println!("cargo::rustc-link-search=native={}", lib_dir.display());
    println!("cargo::rustc-link-lib=dylib={LIB_NAME}");
    println!("cargo::metadata=lib_dir={}", lib_dir.display());
    println!("cargo::metadata=include_dir={}", include_dir.display());
    println!("cargo::metadata=sdk_version={SDK_VERSION}");
    println!("cargo::metadata=sdk_variant={label}");
    Ok(())
}

/// A variant of the SDK archives (`DXFEED_GRAAL_SDK_VARIANT`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Variant {
    /// The regular archive, built by GraalVM Community Edition.
    Ce,
    /// The `-oracle` archive, built by Oracle GraalVM with `-O3`.
    Oracle,
    /// The `-oracle-g1` archive: as `-oracle`, with the G1 garbage collector.
    OracleG1,
}

impl Variant {
    const ALL: [Self; 3] = [Self::Ce, Self::Oracle, Self::OracleG1];

    /// The value of `DXFEED_GRAAL_SDK_VARIANT`, unset or empty for `Ce`.
    fn from_env() -> Result<Self> {
        let Some(value) = env::var_os(VARIANT_VAR).filter(|value| !value.is_empty()) else {
            return Ok(Self::Ce);
        };
        let value = value.to_string_lossy();
        Self::ALL
            .into_iter()
            .find(|variant| variant.name() == value)
            .ok_or_else(|| format!("unknown {VARIANT_VAR}={value}: use ce, oracle or oracle-g1"))
    }

    fn name(self) -> &'static str {
        match self {
            Self::Ce => "ce",
            Self::Oracle => "oracle",
            Self::OracleG1 => "oracle-g1",
        }
    }

    /// The end of the archive name after the platform.
    fn suffix(self) -> &'static str {
        match self {
            Self::Ce => "",
            Self::Oracle => "-oracle",
            Self::OracleG1 => "-oracle-g1",
        }
    }
}

struct Target {
    os: String,
    triple: &'static str,
    platform: &'static str,
}

impl Target {
    fn from_env() -> Result<Self> {
        let var = |name: &str| env::var(name).unwrap_or_default();
        let (os, arch, target_env) = (
            var("CARGO_CFG_TARGET_OS"),
            var("CARGO_CFG_TARGET_ARCH"),
            var("CARGO_CFG_TARGET_ENV"),
        );
        PLATFORMS
            .iter()
            .find(|(o, a, e, _, _)| *o == os && *a == arch && *e == target_env)
            .map(|&(_, _, _, triple, platform)| Target { os, triple, platform })
            .ok_or_else(|| {
                format!(
                    "dxFeed Graal Native SDK {SDK_VERSION} has no build for target {}; supported targets: {}",
                    var("TARGET"),
                    targets_with(Variant::Ce)
                )
            })
    }

    /// Files the linker and the loader need, all at the SDK root.
    fn libraries(&self) -> &'static [&'static str] {
        match self.os.as_str() {
            "windows" => &["DxFeedGraalNativeSdk.dll", "DxFeedGraalNativeSdk.lib"],
            "macos" => &["libDxFeedGraalNativeSdk.dylib"],
            _ => &["libDxFeedGraalNativeSdk.so"],
        }
    }
}

/// Checks that `sdk` holds the libraries and the headers of the SDK.
fn check_sdk(sdk: &Path, target: &Target) -> Result<()> {
    for name in target.libraries().iter().chain(&["dxfg_api.h"]) {
        let path = sdk.join(name);
        if !path.is_file() {
            return Err(format!(
                "{} not found; {SDK_DIR_VAR} must name an unpacked dxFeed Graal Native SDK {SDK_VERSION} archive for {}",
                path.display(),
                target.platform
            ));
        }
    }
    let digest = headers_digest(sdk)?;
    if digest != HEADERS_SHA256 {
        return Err(format!(
            "the headers in {} differ from those of dxFeed Graal Native SDK {SDK_VERSION} (SHA-256 {digest}, expected \
             {HEADERS_SHA256}); the bindings of this crate fit only SDK {SDK_VERSION}",
            sdk.display()
        ));
    }
    Ok(())
}

/// SHA-256 over every `*.h` at the SDK root, sorted by name: the name, NUL, the contents with CRLF turned into LF
/// (Windows archives ship CRLF headers), NUL.
fn headers_digest(sdk: &Path) -> Result<String> {
    let mut names = Vec::new();
    for entry in fs::read_dir(sdk).map_err(|e| format!("cannot read {}: {e}", sdk.display()))? {
        let name = entry
            .map_err(|e| format!("cannot read {}: {e}", sdk.display()))?
            .file_name();
        if let Some(name) = name.to_str().filter(|n| n.ends_with(".h")) {
            names.push(name.to_owned());
        }
    }
    names.sort();
    let mut hasher = Sha256::new();
    for name in names {
        let path = sdk.join(&name);
        let contents = fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        hasher.update(name.as_bytes());
        hasher.update([0]);
        let mut rest = contents.as_slice();
        while let Some(pos) = rest.windows(2).position(|w| w == b"\r\n") {
            hasher.update(&rest[..pos]);
            rest = &rest[pos + 1..];
        }
        hasher.update(rest);
        hasher.update([0]);
    }
    Ok(hex(&hasher.finalize()))
}

/// Copies the libraries into `OUT_DIR/lib`, so cargo puts them on the loader path.
fn copy_libraries(sdk: &Path, target: &Target, out_dir: &Path) -> Result<PathBuf> {
    let lib_dir = out_dir.join("lib");
    fs::create_dir_all(&lib_dir).map_err(|e| format!("cannot create {}: {e}", lib_dir.display()))?;
    for name in target.libraries() {
        let (from, to) = (sdk.join(name), lib_dir.join(name));
        fs::copy(&from, &to).map_err(|e| format!("cannot copy {} to {}: {e}", from.display(), to.display()))?;
    }
    Ok(lib_dir)
}

/// The Rust targets that have an archive of `variant`, separated by `, `.
fn targets_with(variant: Variant) -> String {
    PLATFORMS
        .iter()
        .filter(|&&(_, _, _, _, platform)| ARCHIVES.iter().any(|&(p, v, _)| p == platform && v == variant))
        .map(|&(_, _, _, triple, _)| triple)
        .collect::<Vec<_>>()
        .join(", ")
}

/// A release archive of the SDK.
struct Archive {
    /// The file name without `.zip`.
    name: String,
    #[cfg_attr(not(feature = "download"), allow(dead_code))]
    sha256: &'static str,
}

impl Archive {
    /// The archive of `variant` for the target; an error if the release has none.
    fn new(target: &Target, variant: Variant) -> Result<Self> {
        let sha256 = ARCHIVES
            .iter()
            .find(|&&(platform, v, _)| platform == target.platform && v == variant)
            .map(|&(_, _, sha256)| sha256)
            .ok_or_else(|| {
                format!(
                    "dxFeed Graal Native SDK {SDK_VERSION} has no {} archive for {}, only for {}; set {VARIANT_VAR} to \
                     another variant, or unset it for the regular (ce) archive",
                    variant.name(),
                    target.triple,
                    targets_with(variant)
                )
            })?;
        Ok(Self {
            name: format!("graal-native-sdk-{SDK_VERSION}-{}{}", target.platform, variant.suffix()),
            sha256,
        })
    }
}

#[cfg(not(feature = "download"))]
fn download_sdk(archive: &Archive, _out_dir: &Path) -> Result<PathBuf> {
    Err(format!(
        "set {SDK_DIR_VAR} to an unpacked {}.zip, or enable the `download` feature",
        archive.name
    ))
}

/// Downloads, verifies and unpacks the release archive into `OUT_DIR`, once. With a cache directory the archive is
/// taken from it, or downloaded into it, and kept there.
#[cfg(feature = "download")]
fn download_sdk(archive: &Archive, out_dir: &Path) -> Result<PathBuf> {
    let name = &archive.name;
    let sdk = out_dir.join(name);
    if sdk.is_dir() {
        return Ok(sdk);
    }
    let source = Source {
        url: format!("https://github.com/dxFeed/dxfeed-graal-native-sdk/releases/download/v{SDK_VERSION}/{name}.zip"),
        expected: env::var(SHA256_OVERRIDE_VAR).unwrap_or_else(|_| archive.sha256.to_owned()),
    };

    let cache_dir = cache_dir()?;
    let archive = match &cache_dir {
        Some(dir) => cached_archive(&source, dir, name)?,
        None => {
            let archive = out_dir.join(format!("{name}.zip"));
            source.fetch(&out_dir.join(format!("{name}.zip.part")), &archive)?;
            archive
        }
    };

    // Unpack next to the final directory and rename it into place, so an interrupted build never leaves a partial SDK.
    let unpacking = out_dir.join(format!("{name}.unpacking"));
    if unpacking.exists() {
        fs::remove_dir_all(&unpacking).map_err(|e| format!("cannot remove {}: {e}", unpacking.display()))?;
    }
    unpack(&archive, &unpacking).map_err(|e| format!("cannot unpack {}: {e}", archive.display()))?;
    fs::rename(&unpacking, &sdk).map_err(|e| format!("cannot rename {}: {e}", unpacking.display()))?;
    if cache_dir.is_none() {
        let _ = fs::remove_file(&archive);
    }
    Ok(sdk)
}

/// The cache directory from `DXFEED_GRAAL_SDK_CACHE_DIR`. A relative path is rejected: build scripts run in the
/// package directory, so it would point somewhere the user did not mean.
#[cfg(feature = "download")]
fn cache_dir() -> Result<Option<PathBuf>> {
    let Some(dir) = env::var_os(CACHE_DIR_VAR).filter(|dir| !dir.is_empty()) else {
        return Ok(None);
    };
    let dir = PathBuf::from(dir);
    if dir.is_relative() {
        return Err(format!(
            "{CACHE_DIR_VAR} must be an absolute path, not {}",
            dir.display()
        ));
    }
    Ok(Some(dir))
}

/// Returns the verified archive in the cache, downloading it first when it is missing or does not match the digest.
/// Several builds may share the cache, so each downloads into its own `.part` file and renames it into place.
#[cfg(feature = "download")]
fn cached_archive(source: &Source, dir: &Path, name: &str) -> Result<PathBuf> {
    let archive = dir.join(format!("{name}.zip"));
    if archive.is_file() {
        match file_digest(&archive) {
            Ok(digest) if digest == source.expected => return Ok(archive),
            Ok(digest) => println!(
                "cargo::warning={} has SHA-256 {digest}, expected {}; downloading it again",
                archive.display(),
                source.expected
            ),
            Err(e) => println!(
                "cargo::warning=cannot read {}: {e}; downloading it again",
                archive.display()
            ),
        }
        let _ = fs::remove_file(&archive);
    }

    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    remove_stale_parts(dir, name);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let part = dir.join(format!("{name}.zip.{}-{nanos}.part", std::process::id()));
    match source.fetch(&part, &archive) {
        Ok(()) => Ok(archive),
        // Another build may have put a verified archive in place meanwhile, which also makes the rename fail on
        // Windows while that build reads it.
        Err(_) if file_digest(&archive).is_ok_and(|digest| digest == source.expected) => Ok(archive),
        Err(e) => Err(e),
    }
}

/// Removes `.part` files of downloads that were killed midway, which no later build reuses. A part file older than
/// an hour cannot belong to a running download: each attempt starts the file afresh and gives up after ten minutes.
#[cfg(feature = "download")]
fn remove_stale_parts(dir: &Path, name: &str) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let prefix = format!("{name}.zip.");
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        let stale = || {
            entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|time| time.elapsed().ok())
                .is_some_and(|age| age > Duration::from_secs(60 * 60))
        };
        if file_name.starts_with(&prefix) && file_name.ends_with(".part") && stale() {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// The release archive and its expected SHA-256.
#[cfg(feature = "download")]
struct Source {
    url: String,
    expected: String,
}

#[cfg(feature = "download")]
impl Source {
    /// Downloads the archive to `part`, checks its digest and renames it to `archive`. Removes `part` on failure.
    fn fetch(&self, part: &Path, archive: &Path) -> Result<()> {
        let Self { url, expected } = self;
        let hint = format!("or set {SDK_DIR_VAR} to an unpacked copy of {url}");
        let result = match download(url, part) {
            Err((e, attempts)) => {
                let plural = if attempts == 1 { "" } else { "s" };
                Err(format!(
                    "cannot download {url} after {attempts} attempt{plural}: {e}; check the network {hint}"
                ))
            }
            Ok(digest) if digest != *expected => {
                Err(format!("{url} has SHA-256 {digest}, expected {expected}; {hint}"))
            }
            Ok(_) => fs::rename(part, archive).map_err(|e| format!("cannot rename {}: {e}", part.display())),
        };
        if result.is_err() {
            let _ = fs::remove_file(part);
        }
        result
    }
}

/// SHA-256 of the file at `path`.
#[cfg(feature = "download")]
fn file_digest(path: &Path) -> std::io::Result<String> {
    use std::io::Read;

    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

/// Writes the body of `url` to `path` and returns its SHA-256. Uses the proxy environment variables and the
/// operating system's certificate store. Tries again after a transient failure, such as a timeout or a 502, which
/// GitHub release downloads sometimes give; returns the last error and the number of attempts made.
#[cfg(feature = "download")]
fn download(url: &str, path: &Path) -> std::result::Result<String, (String, u32)> {
    use ureq::tls::{RootCerts, TlsConfig};

    // ureq has no timeouts by default, so a stalled connection would hang the build forever. The global limit
    // assumes the SDK archive downloads within 10 minutes.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(Duration::from_secs(60)))
        .timeout_global(Some(Duration::from_secs(10 * 60)))
        .build()
        .into();
    retry::retry(
        retry::ATTEMPTS,
        || download_once(&agent, url, path),
        |attempt, error, delay| {
            println!(
                "cargo::warning=attempt {attempt} of {} to download {url} failed: {error}; retrying in {} s",
                retry::ATTEMPTS,
                delay.as_secs()
            );
            std::thread::sleep(delay);
        },
    )
}

/// One attempt of `download`. Starts `path` and the digest afresh, so a retry never keeps bytes of a failed attempt.
#[cfg(feature = "download")]
fn download_once(agent: &ureq::Agent, url: &str, path: &Path) -> std::result::Result<String, (retry::Failure, String)> {
    use std::io::{self, Read, Write};

    let network = |e: ureq::Error| (network_failure(&e), e.to_string());
    let local = |e: io::Error| {
        (
            retry::Failure::Permanent,
            format!("cannot write {}: {e}", path.display()),
        )
    };
    let mut response = agent.get(url).call().map_err(network)?;
    let mut body = response.body_mut().with_config().limit(256 * 1024 * 1024).reader();
    let mut file = io::BufWriter::new(fs::File::create(path).map_err(local)?);
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        // The reader wraps ureq errors, such as a timeout, in io::Error; From unwraps them again.
        let n = body.read(&mut buf).map_err(|e| network(ureq::Error::from(e)))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(local)?;
    }
    file.flush().map_err(local)?;
    Ok(hex(&hasher.finalize()))
}

/// Timeouts, failed connections and HTTP 429 and 5xx are transient; other statuses, TLS and protocol errors are not.
#[cfg(feature = "download")]
fn network_failure(error: &ureq::Error) -> retry::Failure {
    match error {
        ureq::Error::StatusCode(status) => retry::status_failure(*status),
        ureq::Error::Io(e) => retry::io_failure(e.kind()),
        ureq::Error::Timeout(_) | ureq::Error::HostNotFound | ureq::Error::ConnectionFailed => {
            retry::Failure::Transient
        }
        _ => retry::Failure::Permanent,
    }
}

#[cfg(feature = "download")]
fn unpack(archive: &Path, dir: &Path) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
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
            std::io::copy(&mut entry, &mut fs::File::create(&path)?)?;
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
