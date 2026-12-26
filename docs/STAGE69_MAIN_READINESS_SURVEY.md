# Stage69 survey — Full re-check of `main` before any rc.4

**Decisions accepted (2026-12-25):** the owner merged this survey (PR
#221) and approved every recommendation: **0a, 1a, 2a, 3a, 4a, 5a** and
the D6 milestones. [M1](STAGE69_MAIN_READINESS.md) records the sweep. The
text below is the proposal as reviewed.

**Original status (2026-12-25): for owner review. Docs only.** No code,
harness, protocol, dependency or verdict change is proposed here.

## Problem

`v1.0.0-rc.3` (Stage64) is frozen on `40c75df`. Since then `main` has
gained three changes that ship code:

- Stage66: Tokio 1.53.4 (#209);
- Stage67: transport lists, fallback and return (#212–#215);
- Stage68: the transport race (#216–#220).

Each stage re-ran only the checks its change touches. The Stage32
network matrix was last run in full on 2026-10-29, the time campaign
the same day, and S5, S6, most of S1–S3 and T1/T2 have not run on any
build that contains Stage66–68. There is no single record of how the
current `main` behaves against every certified verdict, so an rc.4
audit would start without one.

Stage69 proposes that record. It is not a candidate audit: no version
change, archive, tag or release.

## What exists

- Stage32 network matrix: 47 cells, 3 runs each (`chaos.py network`),
  and the time campaign T1/T2, 9 + 9 runs (`chaos.py time`), with the
  PASS rules of `STAGE32_ROBUSTNESS_SPEC.md` §4 and the owner rules that
  followed (F2, F3, the P3 limit, the kernel-tail rule).
- Stage67 S8 (`stage67_fallback.py`) and Stage68 S9
  (`stage68_race.py --s9`).
- Stage12 TLS and Quinn proofs, Stage18 CLI harness, `ci-local.sh`
  full (15 checks), `cargo audit`, Stage20 CI chaos (`tests/stage20_chaos/soak.py`).
- A full 47-cell campaign takes several hours on this host (the 9
  selection cells took about 21 minutes; P5 and P9 cells are the
  slowest, with bounds up to 900 s).

### Certified verdicts to compare against

| Cells | Certified verdict |
|---|---|
| S1-P0–P2, P4–P9 | PASS |
| S1-P3, S2-P3, S3-P3 | EXCLUDED: P3 transfer availability, documented limit |
| S2-P0–P2, P5–P9 | PASS |
| S2-P4 | EXCLUDED under F3 (the harness reports FAIL at the bound while progressing; owner reclassification) |
| S3-P0, P1, P6–P9 | PASS |
| S3-P2 | EXCLUDED (Stage34; retest only under the Stage34 requirements) |
| S3-P4, S3-P5 | EXCLUDED under F3 (harness-enforced rule) |
| S4 (6 cells), S5 (5), S6 (3), S7 (3) | PASS |
| T1, T2 | certified, 9 of 9 each; ±7 days contact-record refusal is the documented limit |
| S8 (Stage67/68), S9 (Stage68) | PASS 3 of 3 |

## Decisions

**S69-D0 — Do Stage69.**
- **0a (recommended):** yes, as M1–M2 below.
- 0b: no; an rc.4 audit runs its own checks when it is called.

**S69-D1 — Build.**
- **1a (recommended):** one release build of `main` at the commit
  where this survey merges, used for every check. Its `werewolfd` and
  `werewolfctl` hashes and the commit are recorded. Docs-only merges
  during the sweep do not restart it; a code merge to `main` during the
  sweep is noted, and the record says which commit it covers.
- 1b: rebuild per check. Rejected: results would not describe one
  binary.

**S69-D2 — Scope.**
- **2a (recommended):** everything listed above except S3-P2:
  - the Stage32 network matrix, 46 cells × 3 runs (138 runs);
  - T1 and T2 (18 runs);
  - S8 and S9 (3 runs each);
  - Stage12 TLS and Quinn proofs, debug and release;
  - Stage18; `ci-local.sh` full; `cargo audit` against a recorded
    RustSec snapshot; Stage20 `soak.py`.

  S3-P2 stays out because Stage34 fixes how and when it may be
  retested; its status is tracked by the 2027-01-24 Quinn check.
- 2b: only what has not run on a Stage66–68 build (S5, S6, the S1–S3
  cells outside the selection set, T1/T2). Faster, but no single run of
  the whole matrix on one binary.
- 2c: 2a plus 30 informational S3-P2 runs with no verdict.

**S69-D3 — Verdict rule.**
- **3a (recommended):** Stage32 §4 and every owner rule exactly as they
  stand; no rule changes. A cell **matches** when it reaches its
  certified verdict in the table above, under the same rule that gave
  it. Any other outcome is a **finding**: recorded with its raw
  outcome, not reclassified, and not replaced by a rerun without an
  owner decision (the Stage38 discipline). An EXCLUDED run whose cause
  is the harness or sandbox, not the daemon, is recorded as such and
  is also a finding until the owner decides.
- 3b: allow one automatic rerun of any non-matching cell. Rejected:
  it decides after seeing the data.

**S69-D4 — Findings during the sweep.**
- **4a (recommended):** the sweep runs to the end, then reports. No fix
  is made inside Stage69; each finding the owner wants addressed gets
  its own stage. A crash, a hash mismatch, a plain-TCP downgrade or a
  fence that does not hold stops the sweep at once and is reported.
- 4b: stop at the first finding of any kind.

**S69-D5 — Output.**
- **5a (recommended):** `docs/STAGE69_MAIN_READINESS.md`: per-check
  results, per-cell comparison with the certified verdict, timings
  next to the last recorded ones, the binary hashes and the RustSec
  snapshot, and one of three readings:
  - **READY:** every check matches;
  - **READY WITH FINDINGS:** only findings the owner accepts in
    writing;
  - **NOT READY:** any other finding.

  The reading is advice for a later rc.4 decision, not an rc.4 audit.
  That audit (Stage64 form: archive, reproducible builds, Stage19,
  upgrade from rc.3) stays a separate owner decision, and S3-P2 still
  blocks a certification claim for the routed QUIC hop.
- 5b: fold the record into `STATUS.md` only.

**S69-D6 — Milestones**, on `main` only, each by its own PR:
- **M1 (sweep):** the runs under D1–D4 and the record (D5). Docs only;
  evidence stays under `target/`, outside Git. Nothing is written into
  the repository while a check runs (the `ci-local` source-preservation
  check).
- **M2 (closure):** `STATUS`, `INDEX`, `CHANGELOG`, and
  `KNOWN_LIMITATIONS` if a finding is accepted as a limit.

## Risks

- **Run time.** Several hours of sandbox runs; a host problem midway
  (suspend, disk) is recorded and the affected cells resume with
  `--from`, which D3 treats as the same sweep only if no code changed.
- **Old harness assumptions.** The S1–S3 workloads were calibrated in
  October 2026 on this host. A cell that now misses its bound with no
  integrity, crash or leak fault is a finding under 3a, not a
  recalibration.
- **No change** to the wire format, crypto, trust, receivers, harness
  rules, dependencies or the frozen releases.
