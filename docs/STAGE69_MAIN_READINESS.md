# Stage69 M1 — Full re-check of `main`

**Owner decisions (2026-12-26):** findings 1, 2 and 4 were accepted as the
P3 limit, after [Stage70](STAGE70_P3_DIAGNOSIS.md) and
[Stage71](STAGE71_S2_SEND_SIDE.md). The reading is now **READY WITH
FINDINGS** ([closure](STAGE69_CLOSURE.md)). The record below is the M1
text as merged.

**Original reading: NOT READY until the owner decides findings 1, 2 and 4.** Every
check outside burst loss (P3) matched its certified verdict. Four
burst-loss cells did not; none of them is a crash, a hash mismatch, a
plain-TCP downgrade, a fence that did not hold, or a leak. If the owner
accepts findings 1, 2 and 4 in writing, the reading becomes **READY WITH
FINDINGS**. Finding 3 is a cell doing better than certified.

This is the M1 record of the [Stage69 survey](STAGE69_MAIN_READINESS_SURVEY.md)
(decisions 0a–5a, accepted 2026-12-25). It is not an rc.4 audit: no
version, archive, tag or release.

## Build

- Commit `6025988` (`main` after #221), clean tree before and after every
  check; no code reached `main` during the sweep.
- `werewolfd` `fbc7d174911633e3af3ddcd3dc3fcbd2dad55023f12df39a5e14dfd420881673`,
  `werewolfctl` `79a632638108f229862d91c5d9c50d6cf064938cf0343a45cf7b4a8dfa53d2f2`
  (the Stage68 M3 binaries). Every chaos segment, S8 and S9 recorded the
  same commit and hashes in its provenance.
- RustSec database `bc59f0e1a3b483937cc168f612e1fee83e0216ec` (1,691
  advisories).
- Run 2026-12-25 21:18 UTC to 2026-12-26 02:55 UTC. Evidence:
  `target/stage69/logs/` and `target/stage32-chaos/results/` (stamps
  below), outside Git.

## Non-chaos checks

| Check | Result |
|---|---|
| `ci-local.sh` full | PASS 15/15 (`target/ci-local/20261225T211807Z`) |
| `cargo audit --deny warnings` | PASS: 208 locked dependencies, no unexcepted advisory |
| Stage12 TLS, debug and release | PASS: 8 cases, every check PASS, identical to Stage68 M3 |
| Stage12 Quinn, debug and release | COMPLETE: every check PASS (17 PASS fields; Stage68 M3's debug run had 16, its release run 17: one more captured Initial packet, each authenticated) |
| Stage18 CLI harness (release) | PASS 7/7 |
| Stage20 `soak.py`, `ci` profile, seed 20261029 | PASS: 72.4 s, 64 hashes and 209,843,972 bytes verified, malformed-log growth 0, no fd or thread growth; the ten echo-server `ConnectionResetError` tracebacks the Stage33 audit describes |
| S8 (Stage67/68) | PASS 3/3 (`20261225T212516Z-stage67`) |
| S9 (Stage68) | PASS 3/3 (`20261225T212859Z-stage68`) |

## Network matrix

46 cells × 3 runs, S3-P2 not run (S69-D2a). The harness stops at any
FAIL; under S69-D4a the sweep resumed at the next cell each time, with
`--cells` over the remaining list. The resumed segments lost only the
P0 times of S1 (1.27 s) and S2 (0.53 s), so their bounds stayed at the
120 s floor either way.

| Segment | Cells |
|---|---|
| `20261225T213229Z-network` | S1-P0 … S1-P3 (stopped at S1-P3) |
| `20261225T214829Z-network` | S1-P4 … S2-P3 (stopped at S2-P3) |
| `20261225T221957Z-network` | S2-P4 (stopped, as certified) |
| `20261225T222755Z-network` | S2-P5 … S4-P3 (stopped at S4-P3) |
| `20261225T234506Z-network` | S4-P5 … S7-P3 |

| Cells | Certified | Now | Match |
|---|---|---|---|
| S1-P0–P2, P4–P9 | PASS | PASS | yes |
| S1-P3 | EXCLUDED (P3 limit) | harness FAIL (run 3) | **finding 1** |
| S2-P0–P2, P5–P9 | PASS | PASS | yes |
| S2-P3 | EXCLUDED (P3 limit) | harness FAIL (run 1) | **finding 2** |
| S2-P4 | EXCLUDED, F3 (harness FAIL at the bound while progressing) | harness FAIL, all three runs at the bound, progressing | yes |
| S3-P0, P1, P6–P9 | PASS | PASS | yes |
| S3-P2 | EXCLUDED (Stage34) | not run | — |
| S3-P3 | EXCLUDED (P3 limit) | PASS 3/3 | **finding 3** |
| S3-P4, S3-P5 | EXCLUDED, F3 | EXCLUDED, F3 (harness rule), all three runs | yes |
| S4-P0, P2, P5, P7, P8 | PASS | PASS | yes |
| S4-P3 | PASS | harness FAIL (run 2) | **finding 4** |
| S5 (5 cells), S6 (3), S7 (3) | PASS | PASS | yes |

42 of 46 cells match. No daemon exited in any run, every completed
transfer's hashes matched, no S7 selection or Fang used plain TCP, every
S6 fence held, and every run was within the leak margins after the 35 s
settle.

### Timings

| Cell | Now (s, per run) | Last recorded |
|---|---|---|
| S1-P2 | 78.8, 65.7, 60.7 | — |
| S1-P5 (2 MiB) | 69.2, 103.2, 58.6 | 38.8, 69.9, 69.6 (2026-10-27) |
| S1-P9 | 46.0, 49.9, 49.4 | — |
| S2-P4 echoed at the bound | 18.9, 19.1, 19.5 MB | 19.4–19.7 MB (2026-10-27) |
| S3-P4 QUIC hop echoed at the bound | 8.2, 8.2, 8.4 MB | 7.1–8.5 MB (2026-10-28) |
| S3-P5 QUIC hop at the bound | 1.90, 1.95, 2.02 MB of 2.10 | 1.87 MB (one run, 2026-10-28) |
| S3-P5 TCP hop | 79.9, 92.3, 81.7 | 40.3, 55.0, 70.7 (2026-10-28) |

S1-P5 and the S3-P5 TCP hop are slower than in October but inside their
bounds; timings are recorded, not asserted (Stage32 X3).

## Time campaign

`20261226T003328Z-time`, the same build: **PASS, 18 of 18 runs**,
matching the certified 9 of 9 for each of T1 and T2.

| Cell | Runs | Certified |
|---|---|---|
| T1-A, T1-B, T1-Y (wall-clock jumps ±60 s to ±8 d) | PASS 3/3 each | certified 9/9; ±7 days contact-record refusal is the documented limit |
| T2-A, T2-B, T2-Y (SIGSTOP 30 s and 300 s) | PASS 3/3 each | certified 9/9 |

## Findings

All four are under P3 (`loss gemodel 5% 15% 75% 0%`, about 19% overall,
in bursts). They are recorded raw; none was rerun or reclassified
(S69-D3a), and no fix was made (S69-D4a).

1. **S1-P3, run 3 (seed 3030), encrypted TCP.** Reached the 120 s bound
   still progressing: 789,472 bytes echoed of 32 MiB, last echo at
   113.3 s, in order. Runs 1 and 2 ended early with a reset (66.1 s,
   107.5 s). The owner's P3 decision (2026-10-28) describes transfers
   that "end early or crawl"; this run crawled. The harness has no P3
   rule, so it reports FAIL. Reading for the owner: within the
   documented P3 limit.
2. **S2-P3, run 1 (seed 3010), QUIC.** The last echo arrived at 17.5 s
   (5,487,910 bytes); from then to the 120 s bound nothing was echoed
   and the session was not reset. Runs 2 and 3 ended early with a reset
   (30.9 s, 42.8 s), as in October (51.0, 56.1, 33.8 s). The P3 decision
   says QUIC under P3 is consistent with the 30 s idle timeout; a
   session silent for 102 s without a reset is not obviously that. The
   daemon logs show only the Fang opening, the October raw results are
   no longer on the host, and S2 is a single-transport Fang that
   Stage67/68 do not touch, so whether this is new since rc.3 (Stage66
   Tokio is the code change on this path) is not established. Reading
   for the owner: needs diagnosis before it can be called the P3 limit.
3. **S3-P3, all three runs PASS** (QUIC hop 67.2, 6.9, 2.7 s; TCP hop
   63.0, 8.3, 70.8 s; hashes match). Certified EXCLUDED because
   transfers did not reliably complete; here they did. Better than
   certified; it does not change the P3 limit, which is about
   availability.

   *Correction (2026-12-27, [Stage72 closure](STAGE72_CLOSURE.md)):* the
   sentence above is wrong. The raw cell
   (`20261225T222755Z-network/cells/S3-P3.json`) shows the TCP hop reset
   in all three runs (11.2 KB, 0 B and 19.6 KB echoed) and the QUIC hop
   reset in run 1 (18.2 KB). Only the QUIC hop completed, in runs 2 and
   3, with matching hashes. The cell is a harness PASS because every
   session ended within the bound. That is within the P3 limit ("end
   early or crawl"), not better than it. No verdict changes.
4. **S4-P3, run 2, encrypted TCP session 35.** One of 50 sequential
   opens with a 1 KiB echo did not end within the 20 s open bound
   (`CLIENT_WINDOW` 15 s + 5 s). The rest of that run: TCP 48 complete,
   1 reset; QUIC 48 complete, 2 resets; runs 1 and 3 PASS. The harness
   does not record whether session 35 had its ACK. A single-transport
   direct Fang does not go through the Stage27 selection: it uses the
   encrypted-TCP listener's own path (`pipe_one_fang_connection` →
   `connect_tcp_session`, with the F1 retry before the challenge). Since
   rc.3 that path changed only by Stage68 M2's split of
   `tcp_session_attempt` into two functions, with the same steps, and by
   Tokio 1.53.4. An established session whose 1 KiB echo stalls under
   burst loss (TCP retransmission backoff) would explain it. Not
   established. Reading for the owner: needs diagnosis, or acceptance
   as the P3 limit applied to S4.

A diagnosis of 2 and 4 would be its own stage, for example an A/B of
the cell against the frozen rc.3 binary with session-phase timestamps.

## Not run

S3-P2 (S69-D2a); a real WAN; IPv6.
