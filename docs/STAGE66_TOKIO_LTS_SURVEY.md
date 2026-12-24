# Stage66 — Tokio update survey

**Decisions accepted (2026-12-24):** the owner merged this survey (PR #204,
`e238ee0`) and accepted every recommendation: **1a** (Tokio 1.53.4 LTS),
**2a** (Stage38 9a, with written acceptance of a `closewait_backpressure`
FAIL), **3a** (lockfile-only pin), **4a** (remove the 0386 ignore in the
same change) and **5a** (`main` only). The procedure is in the
[Stage66 spec](STAGE66_TOKIO_SPEC.md). The text below is the proposal as
reviewed.

**Original status (2026-12-24): for owner review. Docs only.** No dependency, code,
audit-configuration or certification change has been made. Tokio stays at
**1.52.3** on `main`, and RUSTSEC-2026-0386 stays accepted. The frozen
`v1.0.0-rc.1`, `v1.0.0-rc.2` and `v1.0.0-rc.3` tags and archives are
unaffected by anything proposed here.

## 1. Why now

- **RUSTSEC-2026-0386 is still an accepted exception.** It is one of the
  two entries in `.cargo/audit.toml`, alongside the Stage62
  curve25519-dalek disposition. Every audit since Stage33 relies on it.
- **Tokio 1.52 is not a supported line.** Tokio's LTS lines are
  **1.51.x (until March 2027)** and **1.53.x (until September 2027)**, both
  with MSRV 1.71. The 1.52.x line received its last patch, 1.52.4, on
  2026-07-16. It got no backport of the 0386 fix, and it got none of the
  2026-12-11 runtime panic-safety fixes that went to 1.51.7, 1.53.4 and
  1.54.2. Staying on 1.52.3 means any future Tokio fix will need a minor
  version change made under pressure, instead of a patch update.
- The last attempt (Stage35, 1.54.1) was rejected at the S3-P2 gate. Later
  evidence (Stage36/37) showed that the failure mode is present on 1.52.3
  as well. Stage38 then found no practical validated comparative method.
  Nothing has been decided since, so the exception has no end date.

## 2. The advisory and its exposure

RUSTSEC-2026-0386 (2026-10-13, informational: unsound, memory corruption)
concerns the safe `AsyncFd` constructors (`new`, `with_interest`,
`try_new`, `try_with_interest`). They accept any `T: AsRawFd`. Safe code
could therefore register a file descriptor it doesn't own, and close and
reuse it, leading to a use-after-free in the I/O driver. The fix adds
`unsafe` `AsyncFd::register*` constructors and deprecates the safe ones.
Patched versions are `>= 1.51.6, < 1.52.0` and `>= 1.53.3`.

**Exposure, re-checked 2026-12-24:** no `AsyncFd` use in `crates/`. A
scan of every package in the locked Linux dependency graph (other than
tokio itself) found no `AsyncFd` reference. This matches the Stage33
assessment that it is not reachable. The update is hygiene and
supportability, not an active fix.

RUSTSEC-2026-0384 (patched `>= 1.54.1`) affects only 1.54.0, which is
yanked, and is not relevant to any candidate below.

## 3. History

| Stage | Tokio | Outcome |
|---|---|---|
| Stage33 QUIC/TLS remediation | 1.53.3 | **Withdrawn.** The S3-P2 routed TCP hop missed the 120 s bound in 6 of 18 legs on 1.53.3, against 0 of 22 on 1.52.3 builds. The stall is in kernel TCP after Y has relayed everything; the 1.53.x changelogs list no TCP or I/O write change, and the correlation's cause was not identified. Owner decision (b): hold 1.52.3 and accept 0386. |
| Stage35 trial | 1.54.1 | **REJECTED** at the S3-P2 gate: one `CLOSE-WAIT` FAIL (run 28) and two kernel tails in 30 runs. Advisories, fmt, Clippy, Rust/Python tests, acceptance, lab gates and Stage12 proofs passed. The Stage32 QUIC subset was never run. |
| Stage36 A/B diagnosis | 1.52.3 vs 1.54.1 | 120 runs, ABBA/BAAB: **no material regression** detected on TCP or QUIC. The Stage35 `CLOSE-WAIT`-at-bound FAIL **reproduced on 1.52.3**. 1.54.1 accepted *for further certification*, pending an owner decision. |
| Stage37 diagnosis | 1.52.3 | The `CLOSE-WAIT` FAIL traced: **correct behaviour under kernel backpressure** (a frame write on a never-writable socket while retransmissions back off, ended by `TCP_USER_TIMEOUT`). No application defect. |
| Stage38 / M3b | — | Comparative (Layer B) certification **suspended**: no practical validated method (C6 needs about 48–64 quartets, 61–90 h, at δ 7.5 pp). D9 approved as 9a: `advisory_resolved`, `layer_a_status`, `liveness_comparison`, `integration_decision` and `release_certification` are recorded separately. An inconclusive liveness result leaves integration to the owner, who may accept the risk **explicitly in writing**; it is never recorded as non-inferiority. 0386 does not qualify for the 9b emergency path. |

Under the existing no-FAIL rule, the unchanged 1.52.3 baseline itself
fails about 45% of 30-run S3-P2 trials (3 raw FAILs in 150 historical
runs; Stage38 correction). **A strict no-FAIL S3-P2 gate cannot tell a
Tokio regression apart from the baseline's known kernel tail.** Running
Stage35 again on a newer patch would most likely repeat Stage35.

## 4. Upstream status (crates.io, 2026-12-24)

| Version | Date | Line | 0386 | Lockfile effect from 1.52.3 | Notes |
|---|---|---|---|---|---|
| 1.51.7 | 2026-12-11 | **LTS to 2027-03** | patched | tokio only (downgrade) | LTS ends in about 3 months |
| 1.52.3 (current) | 2026-05-08 | unsupported | **affected** | — | 1.52.4 (07-16) is also affected |
| 1.53.4 | 2026-12-11 | **LTS to 2027-09** | patched | tokio only | the 1.53.3 line was withdrawn in Stage33 |
| 1.54.2 | 2026-12-11 | current minor | patched | tokio only | 1.54.1 is the version Stage35/36 tested |
| 1.55.0 | 2026-12-20 | newest | patched | tokio, mio 1.2.0→1.2.6, libc 0.2.186→0.2.192; drops `parking_lot` and 4 related crates | four days old; `full` no longer enables `parking_lot` (a lock implementation change) |

Each 2026-12-11 patch release (1.51.7, 1.53.4, 1.54.2) carries the same
backports. They are runtime panic-safety fixes (join wakers, `LocalSet`
wakers, `current_thread` park, panic payload drop) and `io_uring` fixes;
`io_uring` is unstable and not enabled here. No new RustSec advisory covers
them (database `bc59f0e1`, 2026-12-24). The workspace builds with stable
rustc 1.96.0, above every candidate's MSRV.

## 5. Decisions for the owner

### D1 — Candidate version

- **1a (recommended): 1.53.4, LTS.** It is supported until September 2027,
  and later fixes arrive as patch updates within one minor line. The
  Stage36 A/B evidence was gathered on 1.54.1, which contains every 1.53.x
  change. It showed no material regression and attributed the remaining
  S3-P2 failure to a mechanism present on 1.52.3. The Stage33 1.53.3
  correlation (6 of 18) was not explained. It must be re-examined under
  D2, not assumed away.
- **1b: 1.54.2.** It is the closest relative of the version Stage35/36
  measured, but it is not LTS, so it will stop receiving backports once
  1.55 is current.
- **1c: 1.51.7, LTS.** It is a downgrade that avoids every 1.53.x change,
  but the line expires in March 2027, so another move would follow within
  months.
- **1d: 1.55.0.** Not recommended now: it is days old, and it changes
  `mio`, `libc` and the lock implementation.
- **1e: stay on 1.52.3.** The exception is kept with no end date, on an
  unsupported line.

### D2 — Acceptance rule for the S3-P2 TCP hop

- **2a (recommended): Stage38 9a with explicit written acceptance.**
  1. Layer A must be complete, including the Stage32 QUIC subset that
     Stage35 never reached (S2-P0/P1/P2/P5, S3-P0, S4-P0/P2, S7-P2).
  2. S3-P2 runs as in Stage35 (30 runs, unchanged Stage34 rules), with
     every run classified using the Stage38 D1 vocabulary.
  3. A FAIL that the Stage37 trace classifies as `closewait_backpressure`,
     with no integrity, crash, leak, downgrade, fence or control-plane
     finding, does **not** reject the candidate. It is reported as
     `liveness_comparison = NOT_EVALUATED`, and integration then needs your
     explicit written acceptance of that residual liveness risk.
  4. Any other failure signature, or any Layer A failure, rejects the
     candidate.
- **2b: strict existing rule.** Any S3-P2 FAIL rejects. This is simple,
  but it rejects an unchanged baseline in about 45% of trials, so it mostly
  measures luck.
- **2c: 2a plus a descriptive A/B.** Add a Stage36-style concurrent
  comparison against a 1.52.3 control, for example 30+30 runs in
  alternating blocks. This is evidence for your decision, explicitly
  **not** a non-inferiority claim. It is worth it mainly if D1 is 1a,
  because of the unexplained Stage33 1.53.3 signal.

### D3 — How the version is pinned

- **3a (recommended): lockfile only.** A precise `cargo update -p tokio
  --precise <v>`, as in Stage33/35/50/65. The crate manifests keep
  `tokio = "1"`, and `--locked` builds and the audit gate prevent drift.
  The Stage12 Quinn proof's exact pin `=1.52.3` moves to the candidate.
- **3b: tilde pin.** Add `tokio = { version = "~1.53", ... }` in
  `werewolfd` and `werewolfctl`, so `cargo update` can never leave the LTS
  line. Safer against accidental minor bumps, but it is a manifest change
  that Tokio itself recommends only for projects that want a fixed minor
  line.

### D4 — Audit exception

- **4a (recommended):** remove RUSTSEC-2026-0386 from `.cargo/audit.toml`
  in the same change as the version update. Re-run the Stage40 negative
  check, which must now pass without the entry, and update the Stage33
  reference in `KNOWN_LIMITATIONS.md`/`SECURITY.md`. After this, Stage62's
  0620 is the only exception.
- **4b:** keep the entry until a later release candidate. Not useful: the
  entry would then be an unused ignore.

### D5 — Release consequence

- **5a (recommended):** a `main`-only change. rc.3 stays frozen on 1.52.3,
  and any rc.4 is a separate decision with its own audit.
- **5b:** treat the update as the start of an rc.4 candidate.

## 6. Proposed plan if 1a/2a/3a/4a/5a are accepted

1. **Spec PR (docs only):** the pre-registered S3-P2 classification
   procedure, the run counts, and the exact Layer A list including the
   Stage32 QUIC subset, for owner approval.
2. **Trial on an isolated branch:** precise update to 1.53.4, Stage12
   proof pin, audit without the 0386 entry, fmt/Clippy/tests, both Stage12
   proofs in debug and release, `ci-local.sh` full, Stage32 QUIC subset,
   S3-P2 per D2. All runs use sandbox daemons only; wolf-a, wolf-b and the
   VPS are untouched. Results go in a trial record, kept local until
   reviewed.
3. **Owner decision:** `integration_decision`, with written risk
   acceptance if D2 step 3 applies.
4. **Integration PR:** lockfile, audit configuration and documentation,
   using the usual test → fix → validation → docs commit order.

## 7. Not in scope

No change to the protocol, transport limits, `TCP_USER_TIMEOUT`, Stage34
rules, the F3 rule, the S3-P2 exclusion of the routed QUIC hop (Quinn
#2976), Stage38's suspended Layer B, or any frozen release. This survey
does not claim that any candidate is free of regression.
