# How To Release

A release is the tag `vX.Y.Z` on a commit of `main` whose workspace version is `X.Y.Z` and whose `ReleaseNotes.md` has
the section `## vX.Y.Z`. The tag starts the release workflow (`.github/workflows/release.yml`):

1. It checks the tag against the version and prints the notes section; a mismatch or a missing section fails the
   workflow before anything is built.
2. On Linux x64 and arm64 (Oracle Linux 8 containers, so the executables need glibc 2.28 or newer), Windows x64 and
   macOS arm64, it builds `Tools` and the samples in release, packs the Tools and Samples archives, unpacks them and
   runs `Tools` and a sample from the unpacked folders.
3. It attests the build provenance of each archive, then publishes the GitHub release: the text is the notes section,
   the assets are the eight archives and `SHA256SUMS`.
   `gh attestation verify <archive> --repo dxFeed/dxfeed-graal-rust-api` checks an archive (SECURITY.md).
4. It publishes the crates `dxfeed-graal-sys`, `dxfeed-graal-build` and `dxfeed-graal` on crates.io (see
   [Crates](#crates)). Pushing the tag is the decision to publish: nothing waits for an approval.

The items of a notes section start with the keys of their tickets (`**\[MDAPI-N]\[RUST]**`), as the titles of the pull
requests and their branches do (`[MDAPI-N][RUST] ...`, `feature/MDAPI-N-...`): the release resolves those tickets and
mails its notes.

## Versions

The version follows the Stability section of the README; from 1.0.0 on:

- **major** for a change that breaks code building against the public API outside the feature `experimental`:
  a removed or renamed item, a changed signature, a new required trait bound, a lost `Send` or `Sync`, a field or
  variant added to a type that is not `#[non_exhaustive]`; and for a supported platform that goes;
- **minor** for new API, new fields and variants of `#[non_exhaustive]` types, any change behind `experimental`, a
  move to a newer SDK, and a higher minimum supported Rust version (say so in the notes);
- **patch** for fixes that change no API.

`dxfeed-graal-build` takes the version of the workspace. `dxfeed-graal-sys` has a version of its own, as the README
describes: a major one when the SDK removes or changes a function that it exports, a minor one for a newer SDK that
only adds, and a patch for a fix of the bindings or the build script. Its build metadata names the SDK
(`X.Y.Z+sdk.<SDK version>`), and a release that keeps its version leaves the published crate as it is.

The SemVer job of the CI (`.github/scripts/semver-checks.sh`) checks the public API of `dxfeed-graal` and
`dxfeed-graal-build` against the latest release tag with cargo-semver-checks, without `experimental`. While the
version is that of the release, it checks a change as a minor one (before 1.0.0 as a patch), so a breaking change
shows on its pull request; once the version is bumped, it checks the release as what its version says. Before 1.0.0 a
breaking change is a warning, from 1.0.0 on an error. Run it locally with `cargo install cargo-semver-checks` and
`DOCS_RS=1 bash .github/scripts/semver-checks.sh`.

## Prepare

On a branch, in a pull request:

1. Set the versions; the crate versions follow SemVer of the Rust API, not that of the SDK:

   ```bash
   cargo run -p xtask -- set-version X.Y.Z
   ```

   It sets `[workspace.package] version` in `Cargo.toml`, adds an empty section `## vX.Y.Z` to the top of
   `ReleaseNotes.md` and updates `Cargo.lock`. If the bindings changed, add `--sys A.B.C`: it also sets the version of
   `dxfeed-graal-sys/Cargo.toml` to `A.B.C+sdk.<SDK version>` and the requirement of `dxfeed-graal-sys` in
   `dxfeed-graal/Cargo.toml` and `tools/Cargo.toml`. A version lower than the current one is refused.
2. Write the section `## vX.Y.Z` of `ReleaseNotes.md`.
3. Check the tag, the version of `dxfeed-graal-sys` (its SDK and the dependencies on it) and the notes locally:

   ```bash
   cargo run -p xtask -- release-tag
   ```

   ```bash
   cargo run -p xtask -- release-notes vX.Y.Z
   ```

The pull request runs the release workflow too (it touches `Cargo.toml`): it builds and checks the
archives of every platform and publishes nothing. Merge it when both workflows are green.

## Release

Tag the merge commit on `main` and push the tag (the release workflow stops at once on a tag of a commit that `main`
does not have; the check is in the workflow of the tagged commit, so it catches a mistake, not a changed workflow):

```bash
git switch main
```

```bash
git pull --ff-only
```

```bash
git tag vX.Y.Z
```

```bash
git push origin vX.Y.Z
```

Follow the run on the Actions page. If a job fails for a reason outside the code (a runner, the network), re-run the
failed jobs; the publish job runs once all the archives are built, and the crate jobs right after it (see
[Crates](#crates)). If a job fails before the crates are published and the code has to change, delete the release and
the tag (`git push origin :refs/tags/vX.Y.Z`, `git tag -d vX.Y.Z`), fix it in a pull request and tag again; once a
crate is on crates.io, its version is final, so fix it in the next version. A draft tag (below) tries the whole
release without publishing the crates.

## Prereleases and drafts

The tag decides how the release is published:

- `vX.Y.Z`: a release, marked as the latest one.
- `vX.Y.Z-<suffix>` (`v0.2.0-rc.1`): a prerelease; it needs the version `X.Y.Z-<suffix>` in `Cargo.toml` and the
  section `## vX.Y.Z-<suffix>`.
- A suffix with `draft` (`v0.2.0-draft.1`, with the same version and section): a draft prerelease, seen only by the
  maintainers; publish or delete it on the Releases page, and delete its tag with it.

A trial run that publishes nothing: start the release workflow by hand (Actions, Release, Run workflow) on any branch;
it builds, checks and attests the archives of the workspace version and keeps them as artifacts of the run. A pull
request builds and checks them without attestations.

## Archives

`dxFeedGraalRustApi-<tag>-<arch>-<os>-Tools` and `-Samples`, where `<arch>` is `x86_64` or `aarch64` and `<os>` is
`linux`, `windows` or `osx`: `.zip` on Windows, `.tar.gz` elsewhere. Each one holds a folder of the same name with
`LICENSE` and `bin/`: the executables, the SDK library and, in the Samples archive, the `dxfeed.system.properties` of
the samples that read the default feed. Build and check them locally from a release build, with the tool and the samples of
the experimental tier and the window and terminal samples:

```bash
cargo build --release --locked -p dxfeed-graal-tools -p dxfeed-graal-samples --features dxfeed-graal-tools/experimental,dxfeed-graal-samples/experimental,dxfeed-graal-samples/gui,dxfeed-graal-samples/tui
```

```bash
cargo run -p xtask -- package vX.Y.Z dist
```

## Crates

`dxfeed-graal-sys`, `dxfeed-graal-build` and `dxfeed-graal` go to crates.io; the tools, the samples and xtask are
`publish = false`. CI packs the three crates and builds them from the packages on every pull request
(`cargo package`), so a release commit is known to package.

After the GitHub release, the `crate packages` job of the release workflow packs and builds them, and then the
`crates.io` job publishes them, without a build, in the order of their dependencies (`dxfeed-graal-sys`,
`dxfeed-graal-build`, `dxfeed-graal`). The build runs in a job of its own, with no OIDC token, so that no build script
of a dependency can obtain a crates.io token. The `crates.io` job publishes through
[trusted publishing](https://crates.io/docs/trusted-publishing): no token is stored anywhere. Each of the three
crates has a trusted publisher on crates.io (the crate, Settings, Trusted Publishing): the repository
`dxFeed/dxfeed-graal-rust-api`, the workflow `release.yml` and the environment `crates-io`. The job exchanges its
OIDC token for a crates.io token that lives 30 minutes and is revoked when the job ends. A new crate needs its first
version published by hand (below) before it can have a trusted publisher.

The `crates-io` environment (Settings, Environments) lets only the tags `v*` in and has no required reviewer: the
job publishes as soon as the GitHub release is out.

A draft tag publishes nothing on crates.io. A version that is already there is skipped, so a run that failed halfway
(the network, crates.io) can be re-run after the cause is fixed.

By hand, with a token of the owner, from the clean tag and Cargo 1.90 or newer (`--workspace` publishes in the same
order and skips the crates with `publish = false`); a crate that requires trusted publishing (its Settings) refuses a
token until the owner turns that off:

```bash
git switch --detach vX.Y.Z
```

```bash
cargo publish --dry-run --workspace --locked
```

```bash
cargo publish --workspace --locked
```

If that stops halfway, or `dxfeed-graal-sys` keeps a version that is already there, publish the crates that are not on
crates.io yet one by one, in the same order:
`cargo publish --locked -p <crate>`. Then check the pages of the crates on crates.io and their documentation on
docs.rs, which builds without the SDK (`DOCS_RS`) for the four supported targets (`[package.metadata.docs.rs]`).

A published version cannot be changed or removed, only yanked (`cargo yank --version X.Y.Z <crate>`), and crates.io
treats versions that differ only in the build metadata as one version: a new SDK needs a new version of
`dxfeed-graal-sys`, not only another `+sdk.` suffix.
