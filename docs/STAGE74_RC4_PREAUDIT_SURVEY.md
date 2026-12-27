# Stage74 survey — rc.4 pre-audit (dry run)

**Status (2026-12-27): for owner review. Docs only.** This PR proposes no
code, harness, version, dependency or verdict change. It proposes a
dry run of the Stage64-form candidate audit on `main`, so that when the
Quinn check reports on 2027-01-24, the rc.4 audit needs only S3-P2 and
the owner's go-ahead. Nothing here tags, archives for release, or
changes the version on `main`.

## Why now

`v1.0.0-rc.3` (Stage64, `40c75df`, archive `eef3e2ed…`) is frozen. Since
then `main` has gained shipped-code changes that are in no candidate:

| Commit | Change | Stage |
|---|---|---|
| `758462c` | Tokio 1.52.3 → 1.53.4 (RUSTSEC-2026-0386 fixed; its audit exception removed) | [Stage66](STAGE66_TOKIO_TRIAL.md) |
| `c65ed22`, `adaea8f` | Fang transport lists `quic,tcp` / `tcp,quic` with per-connection fallback and return; unknown transport values refused (`FANG_BAD_TRANSPORT`) | [Stage67](STAGE67_CLOSURE.md) |
| `88c5569` | the two transports raced before OPEN with a 250 ms head start; `fang list` shows `races`, `race_wins` | [Stage68](STAGE68_CLOSURE.md) |
| `a2249b1` | IPv6 peer-facing TCP MSS clamped to 1220 | [Stage73](STAGE73_CLOSURE.md) |

That is 14 files under `crates/` and `Cargo.lock` (the Tokio update),
+1,664/−88 lines in all. Behaviour evidence for these exists on `main` builds:
Stage69 (full re-check, READY WITH FINDINGS), Stage72 (IPv6 under the
impairments) and Stage73 (M2). None of it was gathered on a candidate
binary, which carries an injected version string.

S3-P2 stays EXCLUDED while Quinn #2976 is open (cloud routine
`trig_01HqsSBM5uQPfy5ytv1vx7g6` checks on 2027-01-24).

## What the dry run already shows from reading (2026-12-27)

These were found while writing this survey. None is fixed here.

1. **The CLI contract is behind `main`.** `docs/V1_CLI_CONTRACT.md` still
   lists `--transport quic|tcp|tcp-plain`. It does not describe the
   `quic,tcp` / `tcp,quic` lists, the `FANG_BAD_TRANSPORT` refusal, or
   the `races` / `race_wins` fields in `fang list`. The Stage67 and
   Stage68 closures updated `STATUS` and `KNOWN_LIMITATIONS` but not the
   contract. An rc.4 archive bundles this contract.
2. **Up- and downgrade with transport values are untested.**
   - Upgrade: a Fang profile or service that rc.3 saved with a value
     other than `quic`, `tcp` or `tcp-plain` meant QUIC on rc.3. On
     `main`, activating it is refused with `FANG_BAD_TRANSPORT`. Whether
     such a value can be saved by rc.3 at all (the CLI validates its
     arguments) was not checked.
   - Downgrade: a profile that `main` saved with `quic,tcp` is, on rc.3,
     an unknown value. Since rc.3 opens an unknown value as QUIC
     (`KNOWN_LIMITATIONS`, Stage67), it is expected to open QUIC only;
     this was not run. The Stage19 upgrade harness (`tests/stage19_release/upgrade.py`)
     covers rc.2 ↔ rc.3 intent, not lists.
3. **Release metadata.** `packaging/release.env` still names rc.3:
   `RELEASE_VERSION`, `RELEASE_AUDIT_STAGE=Stage64`, and
   `PRODUCTION_CODE_COMMIT=97d4bbe…`, which is now `a2249b1`.
   `SECURITY_RECORDS` does not list the Stage66 Tokio record.
   `.cargo/audit.toml` now holds only RUSTSEC-2026-0620.

## Decisions

**S74-D0 — Do Stage74.**
- **0a (recommended):** yes, a dry run now (M1) and a closure (M2). The
  real rc.4 audit stays a separate owner decision after 2027-01-24.
- 0b: no; wait and run the whole audit after the Quinn check.

**S74-D1 — Candidate inputs for the dry run.**
- **1a (recommended):** a local, unpushed branch `stage74/rc4-dryrun` off
  `main` that sets the three crate versions and `release.env` to
  `1.0.0-rc.4` (audit stage `Stage74-dryrun`, production-code commit
  `a2249b1`, Stage66 added to `SECURITY_RECORDS`). The archive is built
  from it into `releases/rc4-dryrun/` (ignored), never tagged and never
  merged. The record on `main` states the branch commit and hashes; the
  branch is deleted after M2.
- 1b: build at the current `1.0.0-rc.3` version. Simpler, but the
  archive is mislabelled and an rc.3 → candidate upgrade test means
  little.
- 1c: no build; a checklist only.

**S74-D2 — Gates (the Stage64 table, plus what is new).**
- **2a (recommended):** every Stage64 gate on the dry-run candidate:
  - `cargo audit --deny warnings` against a pinned RustSec snapshot, for
    the workspace and both Stage12 proof lockfiles;
  - SBOM and third-party notices regenerated and checked against the
    lockfile;
  - two locked offline release builds in separate target directories,
    byte-identical archives;
  - the Stage19 archive harness; extracted-version, SBOM and
    builder-path checks;
  - the QUICKSTART loopback flow and the Stage18 CLI harness (7/7) on
    the extracted binaries;
  - upgrade rc.3 → candidate → rc.3 with Pelt, Pack, targets, Silver and
    active Fang intent preserved;
  - `ci-local.sh` full, `git diff --check`.

  New for rc.4:
  - the upgrade test extended with a `quic,tcp` profile: kept on the
    candidate, and on downgrade to rc.3 opened as QUIC (recorded as
    observed);
  - whether rc.3 can save a transport value `main` refuses (finding 2),
    and what the candidate does with it;
  - the CLI contract checked against `main` behaviour (finding 1). The
    gap is recorded; fixing it is a separate docs PR before the real
    audit.
- 2b: the Stage64 table only.

**S74-D3 — Behaviour evidence on the candidate binary.**
- **3a (recommended):** cite Stage69, Stage72 and Stage73 for the full
  matrices, which ran on `main` builds of the same source, and run a
  selection on the dry-run candidate binary: the IPv4 Stage32 selection
  cells (9), S8 and S9, and the Stage72 M-BH / M-1280 cells. That is
  about 1 h.
- 3b: the full 46-cell matrix on IPv4 and IPv6 plus S8/S9 on the
  candidate (about 7 h). Better tied to the artifact; it can be
  required for the real audit instead.

**S74-D4 — S3-P2.** It stays EXCLUDED in the dry run. On 2027-01-24:
- if Quinn #2976 is merged and released, a separate stage updates
  `quinn-proto` (a dependency change, owner-reviewed), runs S3-P2, and
  repeats the dependency gates;
- if not, the owner decides whether rc.4 ships with S3-P2 EXCLUDED, as
  rc.3 did.

**S74-D5 — Findings.** Recorded raw (Stage38). A gate failure or finding
is fixed only through its own owner-reviewed PR, never inside the dry
run. The dry run reads PASS only if every gate passes; otherwise it
reads NOT READY with the findings listed.

**S74-D6 — Milestones**, docs on `main`, each its own PR:
- **M1, dry run:** the D1 branch and archive, the D2 gates, the D3
  runs; record `docs/STAGE74_RC4_DRYRUN.md`.
- **M2, closure:** `STATUS`, `INDEX`, a checklist of what the real audit
  still needs (S3-P2, the contract fix, a fresh RustSec snapshot, the
  owner's go-ahead).

## Risks

- **A dry-run archive looks like a candidate.** It is kept in
  `releases/rc4-dryrun/`, named as a dry run in its audit-stage field,
  never tagged, and its branch is never pushed.
- **Evidence ages.** The RustSec snapshot and any hashes are dated; the
  real audit repeats them on its own release-input commit.
- **Downgrade surprise.** A rc.4 node rolled back to rc.3 silently loses
  TCP fallback on list Fangs. The dry run records it; whether rc.4 docs
  must warn is an M2 item.

## Outside this stage

- No tag, version change on `main`, release or public upload.
- No code or harness change.
- The VPS / real-WAN check (Stage39-D5) stays unrun.
