# Stage64 — 1.0.0-rc.3 candidate audit

**Status: IN PROGRESS.** This record tracks preparation of the private
Linux x86_64 candidate after the frozen `v1.0.0-rc.2`. No tag or public
release is authorized by this audit.

## Candidate scope

- Version: `1.0.0-rc.3`
- Target: `x86_64-unknown-linux-gnu`
- Production-code commit: `ec30713671bea757cf81c4729d5839bf8cd4a751`
  (Stage56 CLI and state-validation change; later commits through Stage63
  contain documentation or CI changes.)
- Dependency graph: `Cargo.lock` at the release-input commit; no dependency
  change is included in the version bump.
- Frozen prior candidates: rc.1 and rc.2 remain unchanged.

The candidate includes merged implementation through Stage56, hosted
Python/acceptance coverage through Stage57, the current Stage58–63 status
records and the Stage62 narrow audit disposition. S3-P2 and S2-P4 remain
excluded; Stage38 comparative certification stays suspended. The release
scope does not claim a real-WAN pass.

## Security and dependency audit

`CARGO_HOME=/tmp/stage64-cargo-home cargo audit --deny warnings --db
/tmp/werewolfproxy-stage62-advisory-db` exited 0 after the rc.3 package
version bump. The RustSec database is at commit
`8cfccd2c20916f01964332b40623bc7cb8e1f211` (1,591 advisories); Cargo scanned
208 locked dependencies. The audit configuration keeps only its documented
exceptions for Tokio RUSTSEC-2026-0386 and the stable-build-specific
RUSTSEC-2026-0620 disposition.

- `Cargo.lock` SHA-256: `bb735a6f61f240d9df462e82f7f5e17af0b658194ae5b0d690cf467b3adc46c6`
- SBOM: 208 components, 155 in the Linux release closure, same lockfile hash
- Third-party notices: 127 deduplicated license texts

The SBOM and notices were regenerated for the rc.3 workspace package
versions. The audit and metadata generation passed before the release-input
commit; hosted CI and package-level checks remain below.

## Release archive and validation

The package builder now bundles the current known-limitations document,
contracts, threat model, security properties and full stage history. The
Stage64 self-audit is excluded to avoid placing a copy of the audit inside
the artifact it evaluates. The archive inventory check requires every
bundled document and verifies every file checksum. This closes the prior
README-to-archive gap where linked documentation had no matching file.

| Gate | Result |
|---|---|
| Stable locked dependency audit | PASS; 0 unexcepted advisories, exact snapshot and command above |
| `cargo check --workspace --offline` after version bump | PASS |
| SBOM and third-party notice generation | PASS; 208 components, 127 distinct license texts |
| `cargo check --workspace --offline`; `git diff --check`; shell/Python syntax checks | PASS |
| Pre-push fast checks | pending |
| Hosted formatting, release build, Clippy and test/acceptance jobs | pending |
| Reproducible rc.3 archive build | pending |
| Stage19 archive inventory, checksums, install/reinstall/uninstall | pending |
| QUICKSTART against extracted rc.3 archive binaries | pending |
| Upgrade compatibility from frozen rc.2 | pending; rc.2 archive must first be reproduced from its audited source commit |

## Freeze boundary

This candidate is not ready to freeze until the final lockfile audit, hosted
CI, reproducible archive, archive harness, QUICKSTART and rc.2 upgrade check
have passed and their exact results are recorded here. The candidate archive
will be built outside the repository and retained for review. A tag or
public upload requires separate final approval.
