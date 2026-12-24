# Stage66 — Tokio 1.53.4 trial record

**Status (2026-12-24): first trial complete. Result under the
pre-registered rules: REJECT (one class-5 TCP-hop leg in K4). The owner
chose option 2: an amended K4 and a fresh S3-P2 run (spec Amendment 1).
Docs only.** This records the trial run under the
[Stage66 spec](STAGE66_TOKIO_SPEC.md) (K1–K7, with C2 and the K4 stop
rule approved). Tokio stays at 1.52.3 on `main`. The RUSTSEC-2026-0386
exception stays in force.

## D9 statuses (Stage38)

| Status | Value |
|---|---|
| `advisory_resolved` | YES on the candidate: `cargo audit` is clean with the 0386 ignore removed (A1, A2). Not on `main`. |
| `layer_a_status` | **FAIL**: K2 and K3 pass; K4 has one class-5 TCP-hop leg (run 4). |
| `liveness_comparison` | NOT_EVALUATED (Layer B suspended, Stage38) |
| `integration_decision` | Owner, 2026-12-24: **option 2**. Amend K4 class 4 and run a fresh S3-P2 ([spec Amendment 1](STAGE66_TOKIO_SPEC.md#amendment-1--k4-class-4-and-a-fresh-s3-p2-run)). Not integrated. |
| `release_certification` | none (decision 5a) |

## K1 — Candidate

- Worktree `target/stage66-tokio/wt`, local branch `stage66/tokio-1.53.4`
  cut from `main` at `a068901`, not pushed. Commits:
  1. `b2e9104 fix(deps): tokio 1.53.4`
  2. `8d08b34 test: Stage12 Quinn proof tokio pin to 1.53.4`
  3. `b4de53a fix(audit): drop RUSTSEC-2026-0386 ignore` (0620 stays)
- `Cargo.lock` SHA-256 `961a0bc15bf21901bd166c5052f2b73d72d914bfbff43754d8ea480bec02730b`;
  Quinn proof lock `85b9cb529157ffadb92db3aae29aa802c32aceeed014886bfd925e27436b7a7d`.
- **How the K1 abort rule was read.** The package set changed only in
  `tokio` (1.52.3 → 1.53.4). Tokio 1.53's `windows-sys` requirement also
  moved five existing Windows-only dependency edges (`errno`, `rustix`,
  `rustls-platform-verifier`, `tempfile`, `winapi-util`) from
  `windows-sys` 0.61.2 to 0.52.0, a version already in the lock. No
  package was added or removed, and the Linux `cargo tree` for
  `werewolfd`/`werewolfctl` differs only in tokio. I treated this as
  "tokio only" and did not abort. The owner may read K1 more strictly.
- Certification build (as `chaos.py` reports it, commit `b4de53a`, clean
  tree, rustc/cargo 1.96.0): `werewolfd`
  `1b182db5b51e420061ba6a8c5465f6bac3647e7a5d814604c2d3808da0f8c916`,
  `werewolfctl`
  `e846acb41a715d8cb5ac007d5e1b6ecd82072ff9400d0f47a7cce2679bbbdd2c`.

## K2 — Layer A gates: all PASS

| # | Gate | Result |
|---|---|---|
| A1 | `cargo audit --deny warnings --no-fetch` against a pinned database (`bc59f0e1`, 1,691 advisories), workspace and both Stage12 proof locks | PASS: 0 vulnerabilities, 0 warnings; no 0386 entry |
| A2 | 0386 re-added / 0620 removed | unchanged / audit fails as expected; both restored |
| A3 | `cargo fmt --check`; Clippy `-D warnings` | PASS |
| A4 | `cargo test --workspace --locked --offline` | PASS: 522 tests, same as `main` at Stage65 |
| A5 | `scripts/ci-local.sh` full | PASS: 15 of 15 (`target/ci-local/20261224T150855Z`) |
| A6 | Stage12 TLS matrix, Quinn proof, debug and release | PASS: TLS 9 of 9, Quinn 16 of 16, both builds |
| A7 | Stage18 CLI harness on the candidate's release binaries | PASS: 7 of 7 |

During A5, the `auto_sync` gate took 162 s, against about 50 s
normally. Two alternating reruns each (`main`: 54 s, 48 s; candidate:
49 s, 48 s) showed this came from the first build, not from the candidate.

## K3 — Chaos cells other than S3-P2: all PASS, all match history

Before comparing, I took the historical verdicts from the Stage32
records. Every cell's historical verdict is PASS (T2: 9 of 9 certified).

| Set | Stamp | Result |
|---|---|---|
| C1: S2-P0/P1/P2/P5, S3-P0, S4-P0/P2, S7-P2 | `20261224T153357Z-network` | 8 of 8 cells PASS, 24 of 24 runs |
| C2 network: S1-P0/P1/P2/P5, S5-P0/P2, S6-P0/P2 | `20261224T155513Z-network` | 8 of 8 cells PASS; S1-P2 67.6–85.7 s, S1-P5 46.9–60.5 s; S5 manual sync applied, automatic sync ran; S6 fences closed in 0.007–0.011 s |
| C2 time: T2 A, B, Y | `20261224T162114Z-time` | 9 of 9 runs PASS |

In every T2 run, the overdue automatic sync ran once, 0.2 s after
resume, with the next run due 59 s later. Every transfer paused for
300 s ended (when A was stopped, at resume, about 301 s; when B or Y was
stopped, during the pause: S2 at 31–41 s, S1 at 61.2–61.4 s). Of the
transfers paused for 30 s, one completed intact (A, 38.0 s) and the
rest ended. No transfer was corrupted. This is the certified shape in
[STAGE32_TIME_CERTIFICATION.md](STAGE32_TIME_CERTIFICATION.md). Y had no
intact 30 s completion, against 1 of 3 in certification; the rule
allows either outcome.

## K4 — S3-P2

`chaos.py network --cells S3:P2 --repeat 10`, stamp
`20261224T181932Z-network`: 30 runs, 512 KiB payload, 120 s bound,
Stage34 rules. The harness reports 29 PASS and 1 FAIL (run 4).

### TCP hop, per leg

| Class | Legs |
|---|---|
| 1 Layer A violation | 0 |
| 2 PASS | 29 |
| 3 Kernel tail | 0 (Stage34/35: 0–2 per 30) |
| 4 `closewait_backpressure` | 0 |
| **5 Unclassified FAIL** | **1 (run 4)** |

| Seed | Completed | Max |
|---|---|---|
| 2010 | 9 of 10 | 75.8 s |
| 2020 | 10 of 10 | 51.3 s |
| 2030 | 10 of 10 | 61.5 s |

**Run 4** (seed 2010) reached the outer bound. Of 524,288 bytes, 251,512
were echoed, all in order. The first echo came at 1.1 s and the last at
105.1 s. All three daemons were alive after settle and within the leak
margins. Y's last socket sample:

```
FIN-WAIT-2 0      0      10.32.3.2:46834 10.32.2.2:8443
CLOSE-WAIT 0      129226 10.32.3.2:8443  10.32.1.2:49616
```

Every class-4 criterion is met but one. The socket toward A is in
`CLOSE-WAIT` with send-q 129,226. There was no reset before the bound,
some bytes were received and the echo was in order. But Y **still holds a
socket toward B**, in `FIN-WAIT-2` with empty queues. K4 requires "Y
holds no socket toward B for that leg", so under the spec as approved
this leg is class 5, and class 5 rejects.

### Note on the class-4 boundary

K4 took the "no socket toward B" clause from the single Stage35 run 28.
The Stage37 trace, which K4 also cites, shows that a Y–B socket can
still exist during the `CLOSE-WAIT` interval ([§8](STAGE37_RELAY_BACKPRESSURE_DIAGNOSIS.md):
"Y's socket to B often held unread data"). A `FIN-WAIT-2` socket toward
B is consistent with the window between steps 6 and 7 of the Stage37
§4 sequence: Y has forwarded A's end to B, and B's end has not yet been
read. So run 4 looks like the Stage37 backpressure shape, not a new
failure kind. But the spec's own definition excludes it, and
reclassifying it after seeing the result would widen a rule post hoc,
which Stage38 does not allow. It is recorded as class 5.

Even under the wider reading, run 4 would be 1 class-4 leg. That still
needs the owner's written acceptance (K4). Under neither reading can the
candidate be integrated without an owner decision.

### QUIC hop (descriptive, not a gate)

Seeds 2010 and 2020 completed 20 of 20 (max 14.0 s). Seed 2030
completed 7 of 10 (median 24.2 s, max 43.1 s), with 3 resets at 8.5 s
(runs 12, 21, 30). This matches the Stage34 rc.2 result (7 of 10, 3
resets) and the Stage35 kind of failure (seed-2030 setup resets). No new
QUIC failure kind appeared. Quinn #2976 remains the open item.

## K5 — Validity

No run was invalid. There was no host suspend, harness error or SUN_LEN
failure, and nothing was repeated. All runs used sandbox daemons only.
wolf-a, wolf-b, the VPS and host `lo` were not touched. K4 was the last
gate, so no later gate is left unrun.

## Owner decision

Options (K4, K7):

1. **Accept the rejection.** Stay on 1.52.3 with the 0386 exception, and
   reassess when a later Tokio LTS patch lands.
2. **Amend K4 and run a fresh trial.** Correct the class-4 definition so
   it allows a Y–B socket in `FIN-WAIT-2` (or any Y–B socket with empty
   queues), pre-register the change, and rerun S3-P2 for 30 new runs.
   Run 4 is not counted under the amended rule.
3. **Survey option 2c:** a descriptive A/B against 1.52.3 on S3-P2.

My recommendation is option 2. The K4 clause is narrower than the trace
it was based on, and everything else in the trial passed. Under any
option, integration (K7) still needs the owner's written decision.

Evidence: `target/stage66-tokio/evidence/` and
`target/stage66-tokio/wt/target/stage32-chaos/results/` (outside Git).
