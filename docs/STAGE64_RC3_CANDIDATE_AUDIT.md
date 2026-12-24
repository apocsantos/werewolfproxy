# Stage64 — 1.0.0-rc.3 candidate audit

**Status: REBUILD IN PROGRESS.** This record
tracks the private Linux x86_64 `1.0.0-rc.3` candidate after the frozen
`v1.0.0-rc.2`. No tag or public release is authorized by this audit.

## Superseded first candidate (2026-11-30)

The first rc.3 candidate passed this audit on 2026-11-30. The details below
describe that build until this record is updated with the rebuild results.
That archive, `2665a1d25e2dd7852cf414526258d2a8503b3c3ef33d193815c70eac7808a6a1`,
built from release-input `6e32760`, was never tagged. On 2026-12-24 the tag
push was stopped by the pre-push audit, because RustSec published
RUSTSEC-2026-0649/0650/0659 for the locked `serde_json` 1.0.149 on
2026-12-06. [Stage65](STAGE65_SERDE_JSON_ADVISORIES.md) (PR #199, merged as
`ab3ce41`) updates the lockfile. The candidate is being rebuilt from a new
release-input commit, with production-code commit `97d4bbe` (the Stage65
dependency update), and every gate below is being repeated.

## Candidate scope

- Version: `1.0.0-rc.3`
- Target: `x86_64-unknown-linux-gnu`
- Release-input commit: `6e32760229cd706960d4399025f9b985ba27dd66`
- `SOURCE_DATE_EPOCH`: `1796067661`
- Production-code commit: `ec30713671bea757cf81c4729d5839bf8cd4a751`
  (Stage56 CLI and state-validation change; release preparation after it
  changes package metadata, documentation and release packaging only.)
- Dependency graph: `Cargo.lock` SHA-256
  `bb735a6f61f240d9df462e82f7f5e17af0b658194ae5b0d690cf467b3adc46c6`;
  no dependency change is included in the version bump.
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
commit; subsequent PRs #194–#197 corrected archive path redaction, the TCP
transport examples in QUICKSTART and the release status.

## Release archive and validation

The package builder bundles the known-limitations document, contracts,
threat model, security properties and full stage history. It redacts the
builder home path from copied historical records, and excludes the Stage64
self-audit to avoid placing a copy of the audit inside the artifact it
evaluates. The archive inventory check requires every bundled document and
verifies every file checksum. The QUICKSTART service commands explicitly
select TCP to match the TCP Pack entries created earlier in the walkthrough.

Two builds from the release-input commit with separate Cargo target
directories and the same source epoch produced byte-identical archives.
The final candidate is outside the repository at
`/tmp/stage64-rc3-final-release-a/werewolfproxy-1.0.0-rc.3-linux-x86_64.tar.gz`.

| Artifact | SHA-256 |
|---|---|
| `werewolfproxy-1.0.0-rc.3-linux-x86_64.tar.gz` | `2665a1d25e2dd7852cf414526258d2a8503b3c3ef33d193815c70eac7808a6a1` |
| outer `SHA256SUMS` | `d9235dabc0d2907ef7e042e8a60a73b76fed8d2db926d0d1a4d7757790a94186` |
| `bin/werewolfd` | `220d572fe3bd63d7fb5ab4bbb23c99e2cc8c2c4faf3b6f1d86e1b07b885e8d27` |
| `bin/werewolfctl` | `3672b2f68a28386bd24da004ba249d042d8c97ae5b432409bdebf39118891a68` |
| `RELEASE-MANIFEST.json` | `0e5c90725b6c83fda009f21e321e9860e2c965ed9e3c452fdedba6c0b1ab6875` |
| inner `SHA256SUMS` | `ca226fa4ae386499dd8e243a805b4432b37c7ad7100f222eabe07f9f32224ce9` |

The manifest records version `1.0.0-rc.3`, release-input commit
`6e32760229cd706960d4399025f9b985ba27dd66`, production-code commit
`ec30713671bea757cf81c4729d5839bf8cd4a751`, and certification status
`Stage64 1.0.0-rc.3 audit candidate`. Both binaries report
`1.0.0-rc.3`. No developer home path is present in the archive.

The frozen RC2 archive was reconstructed from
`ebc8d6b6e5724492309eb556c648b3f5e233ce34`; its SHA-256 matches the frozen
record exactly: `62d35c135a03f41927f9f70ec8ff2756829bbc4415b4a4993e1a4faa4b1289a3`.
Its inner checksums pass and both binaries report `1.0.0-rc.2`.

| Gate | Result |
|---|---|
| Stable locked dependency audit | PASS; 0 unexcepted advisories, exact snapshot and command above |
| `cargo check --workspace --offline` after version bump | PASS |
| SBOM and third-party notice generation | PASS; 208 components, 127 distinct license texts |
| `cargo check --workspace --offline`; `git diff --check`; shell/Python syntax checks | PASS |
| Pre-push fast checks (PRs #193–#197) | PASS: Python unit tests, advisory audit, `ci-local.sh --fast` |
| Hosted Rust CI (PR #193, run `46485946415`) | PASS: formatting, release build, Clippy, Rust tests, Python unit tests and disposable acceptance |
| Hosted Rust CI (PRs #194–#197; runs `46488364048`, `46490202560`, `46494003563`, `46496395659`) | PASS: all jobs in all four runs |
| Two locked offline release builds | PASS; separate target directories, byte-identical archive SHA-256 above |
| Stage19 archive harness | PASS: inventory/checksums, install layout, no identity creation, idempotent reinstall, tamper and unsafe-path rejection, uninstall preserves Den |
| Extracted archive version and path checks | PASS: both binaries report rc.3; no builder-home path remains |
| QUICKSTART local loopback flow | PASS: TCP and QUIC Fangs, status/doctor, named and published services, discovery/import/connect and third-node relay forwarding; extracted RC3 binary hashes match the final archive |
| Stage18 CLI provisioning harness | PASS: bootstrap, TCP forwarding, Fang restart intent, concurrent protected-state mutation, Silver fence/recovery, revocation and doctor corruption detection |
| Upgrade from frozen rc.2 to rc.3 and back | PASS: Pelt, Pack, targets, Silver and active Fang intent preserved; forwarding works after upgrade and downgrade; Den digests unchanged |
| `git diff --check`, shell and Python syntax checks | PASS |

## Freeze boundary

No unresolved release blocker remains within the declared private candidate
scope. S3-P2 remains excluded while Quinn PR #2976 is open; Stage38
comparative certification remains suspended; this candidate makes no
real-WAN certification claim. Those limits are recorded in
`KNOWN_LIMITATIONS.md` and the referenced stage records. The candidate
archive is built outside the repository and retained for review. A tag or
public upload requires separate final approval.
