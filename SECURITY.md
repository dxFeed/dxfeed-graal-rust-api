# Security Policy

## Supported Versions

Security fixes are made in the next release of the crates. Only the latest release is supported: before you report,
check that the problem is still there in it.

## Reporting a Vulnerability

Please do not report security vulnerabilities in public issues, discussions or pull requests.

Report them privately through GitHub:
[Report a vulnerability](https://github.com/dxFeed/dxfeed-graal-rust-api/security/advisories/new)
(the **Security** tab of the repository → **Report a vulnerability**). Only you and the maintainers see the report.

Please include:

- the version of the crates (and of the Graal Native SDK, if you changed it), the Rust toolchain and the platform;
- what an attacker can do and under which conditions;
- the steps or a minimal program that reproduce the problem;
- a fix or a workaround, if you have one.

## What Happens Next

1. We confirm that we received the report and ask questions in the report itself, if needed.
2. If the problem is confirmed, we prepare a fix in private and agree with you on the date of the disclosure.
3. We release the fix and publish a security advisory, with a CVE where it applies, and a RustSec advisory for the
   crates. We credit you in the advisory, unless you ask us not to.

If the problem is not a vulnerability, we tell you why and close the report; a plain bug can then go to a public issue.

## Scope

In scope: the crates `dxfeed-graal`, `dxfeed-graal-sys` and `dxfeed-graal-build`, the Tools and the samples of this
repository, and the way this repository builds and publishes its releases.

The crates run on the [Graal Native SDK](https://github.com/dxFeed/dxfeed-graal-native-sdk), which contains GraalVM
and the Java libraries of dxFeed. Report problems in the SDK here as well: we forward them to the team of the SDK.

Not a vulnerability:

- a panic caused by a call that the documentation forbids, or undefined behaviour reached only through `unsafe` code
  outside of the crates (for example, raw items of `dxfeed-graal-sys` used against their documented contract);
- the demo addresses, demo credentials and test data in the samples and the documentation;
- a finding of an automated scanner without a shown way to exploit it.

## Release Archives

Each Tools and Samples archive of a GitHub release has a build provenance attestation. Check that an archive was
built by the release workflow of this repository:

```bash
gh attestation verify dxFeedGraalRustApi-<tag>-<arch>-<os>-Tools.tar.gz --repo dxFeed/dxfeed-graal-rust-api
```
