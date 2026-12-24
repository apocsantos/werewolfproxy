# Stage65 — serde_json advisory remediation

**Date:** 2026-12-24

**Result: PASS on branch `stage65-serde-json-advisories`, for owner review.**
Precise lockfile updates clear the three serde_json advisories and the
yanked pin-project-lite release. They were found after the Stage64 rc.3 audit.
No production source, wire format, handshake, trust or fallback behaviour
changed. The rc.3 candidate archive recorded in
[Stage64](STAGE64_RC3_CANDIDATE_AUDIT.md) was built from the previous lockfile
and is **not** updated by this stage.

## Finding

Tagging `v1.0.0-rc.3` was attempted on 2026-12-24. It was stopped by the
pre-push `ci-local.sh --fast` audit, so no tag was pushed. RustSec had
published new advisories on 2026-12-06 for the locked `serde_json` 1.0.149:

| Advisory | Issue | Fixed in |
|---|---|---|
| RUSTSEC-2026-0649 | Deserializing `RawValue` from a `Map` skips JSON validation | 1.0.157 |
| RUSTSEC-2026-0650 | Parsing `Value` from untrusted input can overflow the stack (RawValue magic key bypasses the 128-depth limit) | 1.0.157 |
| RUSTSEC-2026-0659 | Deserializing a `bool` map key can produce a non-UTF-8 error message (UB) | 1.0.156 |

The audit also warned that `pin-project-lite` 0.2.17 was yanked. That crate
is transitive through Tokio and Quinn, and 0.2.19 is the current
non-yanked release.

## Exposure assessment

- **0649 / 0650:** both need serde_json's `raw_value` feature. No crate in
  the workspace or the Stage12 proof graphs enables it. In 1.0.149,
  `Value`'s map visitor handles the RawValue key only under
  `#[cfg(feature = "raw_value")]`. Without the feature the key is an
  ordinary object key, and depth stays limited to 128. Peer handshake lines are
  also capped at `MESSAGE_LIMIT` (4096 bytes); the advisory's crashing
  payload is far larger.
- **0659:** no `HashMap`/`BTreeMap`/`Map` with a `bool` key exists in the
  crates or tests.

None of the three is reachable in the supported build. The update is
dependency hygiene, and it lets the release audit gate pass without new
exceptions.

## Change

1. `test: reject hostile JSON handshake lines`. A `werewolfd` handshake
   unit test feeds the biggest advisory-style RawValue payload that fits in
   `MESSAGE_LIMIT`, plus a 1000-deep array, to the peer-line parser. It
   asserts that both are rejected without exhausting the stack, and that the
   400-layer advisory payload cannot fit in one line. It passes on both the
   old and new versions; it protects against `raw_value` being enabled later.
2. `deps: serde_json 1.0.157 and pin-project-lite 0.2.19`. Precise
   `cargo update -p … --precise` in the workspace and both Stage12 proof
   lockfiles. The proofs' exact pins (`=1.0.149`) move to `=1.0.157`. No other
   package version changed. The Quinn proof lock's stale `werewolf-core`
   path label also refreshed from rc.2 to rc.3; that is a path crate, not a
   registry dependency. Root manifests and `audit.toml` are unchanged, and
   no exception was added.
3. `release: regenerate SBOM for serde_json update`. `generate-sbom.py`
   gives 208 components and 127 license texts, the same as Stage64. Only
   versions, checksums and the lock hash changed, as `make-release.sh`
   requires.

| Lockfile | SHA-256 |
|---|---|
| `Cargo.lock` | `dbd79c0bc07a14fa4247ad6467ec93764069321908e476354a3ef27139cfe2c1` |
| `tests/stage12_quinn_auth/Cargo.lock` | `d3bfd245769ca940ad2db7d20cdb881deb60b323d2b2fbfa8a5db89346670bf0` |
| `tests/stage12_tls_auth/Cargo.lock` | `39155398c0ebc26de6247f211c2d3e2cb60141ec4331e970da47ab08c1152039` |

## Validation

RustSec database `b935532369496f94343cd356147c9516516e0f42` (1,691
advisories), cargo-audit 0.22.2, rustc 1.96.0 stable.

| Gate | Result |
|---|---|
| `cargo audit --deny warnings` (workspace, 208 crates) | PASS; only the documented 0386/0620 exceptions apply |
| `cargo audit --deny warnings --file` for each Stage12 proof lock, run from the repository root so `audit.toml` applies | PASS |
| `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `cargo test --workspace --locked --offline` | PASS: 522 passed, 0 failed |
| Stage12 TLS proof, debug and release (Stage12B11 commands) | PASS: 9/9 checks each |
| Stage12 Quinn proof, debug and release (Stage12C1 commands) | PASS: 16/16 checks each |
| `scripts/ci-local.sh` full | PASS 15/15: Python unit, audit, acceptance, 12 lab gates |
| `git diff --check` | PASS |

Run from the proof directory itself (where no `audit.toml` exists),
`cargo audit` reports the two already-accepted root exceptions (0386 and
0620) for the Quinn proof lock. This is not a new finding.

## Release consequence

The rc.3 archive `2665a1d2…a6a1` has the old lockfile, and its bundled
SBOM lists serde_json 1.0.149. After this stage merges, the owner chooses
between:

- **(a)** rebuild rc.3 from a new release-input commit that includes this
  stage, repeat the Stage64 gates, and update that record (nothing was
  tagged, so the name is still free); or
- **(b)** tag the existing rc.3 archive with recorded exceptions for these
  three advisories, which the assessment above supports.

Option (a) is recommended. Frozen rc.1 and rc.2 are unchanged. S3-P2
remains excluded (Quinn PR #2976 still open; quinn-proto 0.11.19).
