# Stage64 — 1.0.0-rc.3 candidate audit

**Status: PASS — frozen as `v1.0.0-rc.3`.** This record tracks the private
Linux x86_64 `1.0.0-rc.3` candidate after the frozen `v1.0.0-rc.2`. The owner
approved the tag on 2026-12-24. No public release is authorized by this
audit.

## Freeze (2026-12-24)

- Annotated tag `v1.0.0-rc.3` (tag object `1b6d4dc3a80e8d5cee544421ae2499db1f65cef7`)
  points at `40c75df8d13db39988af29ab8320f10bbd791870`, the audit-record
  commit, following the rc.2 precedent. Its parent `fd461a8` is the
  release-input commit. Both reached `main` through PR #200 (merge
  `df8e9fb`).
- The frozen archive is `eef3e2ed956dae5b16b30beaf80af5f895c15167370195a5af827d6ca68ecf9b`.
  It was rechecked before tagging and is retained outside Git in
  `releases/v1.0.0-rc.3/`.
- The tag push re-ran the pre-push `ci-local.sh --fast` gate (Python unit
  tests and `cargo audit --deny warnings` against the then-current RustSec
  database), and it passed.
- The archive's own README, SECURITY and status pages keep the pre-freeze
  "under audit" wording. The archive is not rebuilt for that wording, so
  the frozen artifact stays the one audited here.

## Superseded first candidate (2026-11-30)

The first rc.3 candidate passed this audit on 2026-11-30. It was built from
release-input `6e32760229cd706960d4399025f9b985ba27dd66`, production-code
commit `ec30713`, and `Cargo.lock` `bb735a6f…c6c6`. Its archive SHA-256 was
`2665a1d25e2dd7852cf414526258d2a8503b3c3ef33d193815c70eac7808a6a1`. That
archive was **never tagged** and is superseded.

On 2026-12-24 the `v1.0.0-rc.3` tag push was stopped by the pre-push audit.
RustSec had published RUSTSEC-2026-0649/0650/0659 for the locked
`serde_json` 1.0.149 on 2026-12-06, and `pin-project-lite` 0.2.17 had been
yanked. [Stage65](STAGE65_SERDE_JSON_ADVISORIES.md) (PR #199, merged as
`ab3ce41`) assessed the advisories as not reachable in the supported build
and updated both crates precisely. Every gate below was repeated on the
rebuilt candidate. The first candidate's full evidence remains in this
file's Git history (`a3ba3e7`).

## Candidate scope

- Version: `1.0.0-rc.3`
- Target: `x86_64-unknown-linux-gnu`
- Release-input commit: `fd461a8569576910dfe2a09532d3145d7f210b6c`
- `SOURCE_DATE_EPOCH`: `1798113997` (release-input commit time)
- Production-code commit: `97d4bbe8cc9be385212b1393a8bc89f62a647237`
  (Stage65 dependency update: serde_json 1.0.157, pin-project-lite 0.2.19).
  The last source change to shipped code is still Stage56 `ec30713`; the
  Stage65 handshake test is `#[cfg(test)]` only.
- Dependency graph: `Cargo.lock` SHA-256
  `dbd79c0bc07a14fa4247ad6467ec93764069321908e476354a3ef27139cfe2c1`
- Frozen prior candidates: rc.1 and rc.2 remain unchanged.

The candidate includes merged implementation through Stage56, hosted
Python/acceptance coverage through Stage57, the current Stage58–63 status
records, the Stage62 narrow audit disposition and the Stage65 dependency
update. S3-P2 and S2-P4 remain excluded; Stage38 comparative certification
stays suspended. The release scope does not claim a real-WAN pass.

## Security and dependency audit

`cargo audit --deny warnings --no-fetch --db <copy>` exited 0 for the
workspace lockfile on the release-input commit. The copy was pinned to
RustSec commit `b935532369496f94343cd356147c9516516e0f42` (1,691
advisories). Cargo scanned 208 locked dependencies (cargo-audit 0.22.2). The
same command with `--file` passed for both Stage12 proof lockfiles. It was
run from the repository root, so `audit.toml` applies. The audit
configuration keeps only its documented exceptions: Tokio
RUSTSEC-2026-0386 and the stable-build-specific RUSTSEC-2026-0620
disposition.

- `Cargo.lock` SHA-256: `dbd79c0bc07a14fa4247ad6467ec93764069321908e476354a3ef27139cfe2c1`
- SBOM: 208 components, 155 in the Linux release closure, same lockfile
  hash; it lists serde_json 1.0.157 and pin-project-lite 0.2.19
- Third-party notices: 127 deduplicated license texts

## Release archive and validation

The package builder bundles the known-limitations document, contracts,
threat model, security properties, full stage history and the security
records listed in `packaging/release.env`, which now include Stage65. It
redacts the builder home path from copied historical records and leaves out
this Stage64 self-audit, so the artifact does not contain its own audit. The
archive inventory check requires every bundled document and verifies every
file checksum.

Two builds from the release-input commit produced byte-identical archives.
They used separate Cargo target directories (`target/stage64-rebuild-a`,
`-b`) and the same source epoch. The candidate is retained outside Git at
`releases/v1.0.0-rc.3/` (ignored). The superseded first archive is kept
beside it in `releases/v1.0.0-rc.3-superseded-2665a1d2/`.

| Artifact | SHA-256 |
|---|---|
| `werewolfproxy-1.0.0-rc.3-linux-x86_64.tar.gz` | `eef3e2ed956dae5b16b30beaf80af5f895c15167370195a5af827d6ca68ecf9b` |
| outer `SHA256SUMS` | `13444eac616bb20fe6166785e87c3eba82f172312739eb44c85cf7a7e7a9dd5f` |
| `bin/werewolfd` | `c99f9cacdeee9d3d275f63644307e34cf512e0bffc1167562989982815a8d84c` |
| `bin/werewolfctl` | `fc1cc8aec6226d0e5db08fb6519ccece088103d948fcb0731f794c571eb2f1d9` |
| `RELEASE-MANIFEST.json` | `40e205fbde5e91d41f7c54617f4915a18a78eb4b0dab40873b4f799c6a63c3d3` |
| inner `SHA256SUMS` | `5a1191e32b210b91374d98dff8a492b70be9587061b9240435eddddeaea6213e` |

The manifest records version `1.0.0-rc.3`, release-input commit
`fd461a8569576910dfe2a09532d3145d7f210b6c`, production-code commit
`97d4bbe8cc9be385212b1393a8bc89f62a647237`, the lockfile hash above and
certification status `Stage64 1.0.0-rc.3 audit candidate`. Both binaries
report `1.0.0-rc.3`. No developer home path is present in any archive file
or in the daemon binary's strings.

The frozen rc.2 archive reconstructed for Stage64 from
`ebc8d6b6e5724492309eb556c648b3f5e233ce34` still matches the frozen record
exactly: `62d35c135a03f41927f9f70ec8ff2756829bbc4415b4a4993e1a4faa4b1289a3`.
Its inner checksums pass and it reports `1.0.0-rc.2`.

| Gate | Result |
|---|---|
| Stable locked dependency audit (workspace + both Stage12 proof locks) | PASS; 0 unexcepted advisories, pinned snapshot above |
| Stage65 validation on `main` inputs (PR #199) | PASS: fmt, Clippy, 522 Rust tests, Stage12 TLS 9/9 and Quinn 16/16 in debug and release, `ci-local.sh` full 15/15 |
| Hosted checks on PR #199 | PASS: all 12 (formatting, Clippy, tests, release build, CodeQL) |
| `ci-local.sh --fast` and `cargo check --workspace --offline` on the release-input commit | PASS (pre-push hook also passed) |
| Hosted Rust CI on PR #200 (release-input commit) | PASS: all 12 (runs `51583114289`, `51583121562`, CodeQL `51583117765`): formatting, Clippy, tests, release build, CodeQL |
| Two locked offline release builds | PASS; separate target directories, byte-identical archive SHA-256 above |
| Stage19 archive harness | PASS: inventory/checksums, install layout, no identity creation, idempotent reinstall, tamper and unsafe-path rejection, binaries run outside the checkout, uninstall preserves Den |
| Extracted archive version, SBOM and path checks | PASS: both binaries report rc.3; bundled SBOM lists serde_json 1.0.157; Stage65 record present, Stage64 absent; no builder-home path |
| QUICKSTART local loopback flow | PASS: TCP and QUIC Fangs, status/doctor, named and published services, discovery/import/connect and third-node relay forwarding, run on the extracted binaries whose hashes are above |
| Stage18 CLI provisioning harness | PASS 7/7: bootstrap, TCP forwarding, Fang restart intent, concurrent protected-state mutation, Silver fence/recovery, revocation and doctor corruption detection |
| Upgrade from frozen rc.2 to rc.3 and back | PASS: Pelt, Pack, targets, Silver and active Fang intent preserved; forwarding works after upgrade and downgrade |
| `git diff --check` | PASS |

Harness note: the Stage18, upgrade and QUICKSTART harnesses ran with a
short private `mktemp -d /tmp/s65.XXXX` parent. A first Stage18 attempt
with a longer parent failed before any test step, because its control
socket path exceeded the Unix `SUN_LEN` limit (`werewolfctl: path must be
shorter than SUN_LEN`). That attempt was an environment error, not a
candidate result.

## Freeze boundary

No unresolved release blocker remains within the declared private candidate
scope. S3-P2 remains excluded while Quinn PR #2976 is open (quinn-proto is
still 0.11.19 as checked on 2026-12-24). Stage38 comparative certification
remains suspended, and this candidate makes no real-WAN certification claim.
Those limits are recorded in `KNOWN_LIMITATIONS.md` and the referenced stage
records. The advisory audit is dated evidence for the snapshot above; a tag
push re-ran the audit against the current database and passed. A public
upload requires separate final approval.
