# How To Develop

Regenerate the bindings after an SDK update (needs libclang; set `LIBCLANG_PATH` if another one is found first). The
functions that `dxfg-api.json` of the SDK marks deprecated are left out; the deprecated functions that an earlier
version of `dxfeed-graal-sys` had stay as `#[deprecated]` declarations in `dxfeed-graal-sys/src/lib.rs` until the next
major version. Use a recent libclang (LLVM 23 made the committed file): an old one drops the documentation of the
macros, `@experimental` included.

```bash
cargo run -p xtask -- gen-bindings <unpacked SDK dir>
```

Then check the bindings against the description of the SDK API, `dxfg-api.json` of the same SDK: every function bound
with its number of parameters (not their types), except the deprecated ones; every bound SDK function described; every
macro bound, with its value when that is an integer; the same tier (`@experimental` or not) of the functions, types and
macros; the SDK version of the bindings, `dxfeed-graal-sys` and `xtask`; the advanced revision; the features of the
SDK, of the bindings and of `system::feature`. It also fails when a Rust source names a deprecated SDK function outside
a comment, except its `#[deprecated]` declaration.

```bash
cargo run -p xtask -- check-api <unpacked SDK dir>
```

Check that a sample (`WriteTapeFileSample`) runs outside cargo with only the deployed library next to it, fails without
it, and that a rebuild does not copy the library again:

```bash
cargo run -p xtask -- check-deploy
```

The tests expect no `DXFEED_*` environment variables except the build ones (`DXFEED_GRAAL_SDK_*`): the SDK reads them
as system properties in every test process.

The cargo feature `experimental` adds items, so run clippy, rustdoc and the tests with and without `--all-features`.

Check that the stable API uses no SDK function, structure or constant marked `@experimental` outside
`xtask/experimental-allowlist.txt`: the check expands the crate without the feature (with `RUSTC_BOOTSTRAP` for
`-Zunpretty`, into `target/xtask-expand`), looks for the names in its code, not in its documentation, and also fails on
an entry that is no longer used or no longer experimental. Put new code that uses one behind the feature, or add the
item to the allowlist with the reason; remove the entries that an SDK release stabilizes.

```bash
cargo run -p xtask -- check-experimental
```

CI (`.github/workflows/build.yml`) runs the same checks on a pull request and a push to main: on Linux, fmt, rustdoc
(also without the SDK, as on docs.rs), `check-experimental`, `check-api` with the SDK that rustdoc unpacked, and the
packages of the published crates (`cargo package`, see [HOW_TO_RELEASE.md](HOW_TO_RELEASE.md#crates)); on Linux x64 and
arm64, Windows x64 and macOS arm64 and x64, clippy and the tests in debug and release, each with and without
`--all-features`, then `check-deploy`, then `dxfeed-graal` without its default feature `download` (no HTTP, TLS or
archive crate, while the default build has them; a failure without `DXFEED_GRAAL_SDK_DIR`; the tests of
`dxfeed-graal-sys` with it), and on Linux x64 that a `DXFEED_GRAAL_SDK_SHA256` that does not match fails the build and
leaves the cached archive as it is; the tests with `--all-features` and `check-deploy` with the `oracle` variant of the
SDK on Windows x64 and Linux x64 and with `oracle-g1` on Linux x64, and on Windows that a variant without an archive for
the target and an unknown variant fail the build; and `cargo check` on the minimum supported Rust version. It uses the
toolchain set in the workflow (`RUSTUP_TOOLCHAIN`); update it there together with the code that a newer clippy needs.

The release workflow (`.github/workflows/release.yml`, see [HOW_TO_RELEASE.md](HOW_TO_RELEASE.md)) also runs on a pull
request that touches it, the setup action, `xtask`, the tools, the samples, the deployment of the SDK library,
`ReleaseNotes.md` or the root manifest: it builds and checks the Tools and Samples archives of every platform and
publishes nothing. Its toolchain (`RUSTUP_TOOLCHAIN`) is the one of `build.yml`; change them together.

The advisories workflow (`.github/workflows/advisories.yml`) checks the RustSec advisories of the dependencies on main
weekly, as the lint job of CI does when the code changes. A failure asks for an update of the crate, or for an entry in
`deny.toml` with the reason if the advisory does not apply. Its toolchain is the one of `build.yml` too.

Dependabot (`.github/dependabot.yml`) proposes the updates of the actions and the cargo dependencies weekly. Two pins
are updated by hand:
- the Oracle Linux 8 image of the release (`container` in `release.yml`), pinned by the digest of its multi-platform
  index: take the new one with `docker buildx imagetools inspect oraclelinux:8` (the `Digest` line) and change both
  entries;
- rustup-init (`RUSTUP_VERSION` and the digests in `.github/actions/setup/action.yml`), used where a runner has no
  rustup: take the version from https://static.rust-lang.org/rustup/release-stable.toml and the digests from
  `https://static.rust-lang.org/rustup/archive/<version>/<target>/rustup-init.sha256` for `x86_64-unknown-linux-gnu`
  and `aarch64-unknown-linux-gnu`.

Each published crate carries `LICENSE`, a copy of the one of the workspace; the CI checks that the copies match and
that the packages have them.
