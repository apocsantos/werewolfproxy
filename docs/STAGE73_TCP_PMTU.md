# Stage73 M2 — IPv6 TCP MSS clamp, verification

**Merged 2026-12-27 (#232).** The owner accepted S3-P5 as a limit of the clamp; it stays certified EXCLUDED (F3). See the [Stage73 closure](STAGE73_CLOSURE.md).

**Original status (2026-12-27): for owner review, with one finding (S3-P5).**
This is the M2 record of the [Stage73 survey](STAGE73_TCP_PMTU_SURVEY.md).
It runs the S73-D5 set against the [M1 clamp](STAGE73_M1_CLAMP.md) on
`main`. Every expectation was fixed in the survey before any run. Results
are recorded raw; nothing was rerun or reclassified (Stage38).

**Reading:** the clamp does what the survey expected. Encrypted and plain
TCP now cross an IPv6 path-MTU black hole, and IPv4 is unchanged. One
IPv6 regression cell, S3-P5, no longer matches its certified verdict.
Its TCP hop is slower than before, and the harness records it as a
FAIL. That needs an owner decision (see [Finding](#finding-s3-p5-for-the-owner)).

## Build

| Item | Value |
|---|---|
| Commit | `3aff574` (`main`, M1 merge), branch `stage73/m2-verify`, tree clean before and after |
| "After" build | certification build, `werewolfd` `b3193a58a7ed279f38535df8aa6ead42759c3608b8eecfd8557a788b34206806`, `werewolfctl` `79a632638108f229862d91c5d9c50d6cf064938cf0343a45cf7b4a8dfa53d2f2`; rustc 1.96.0 |
| "Before" build | the Stage69 binaries, `werewolfd` `fbc7d174911633e3af3ddcd3dc3fcbd2dad55023f12df39a5e14dfd420881673` (`--bins target/stage73/before`) |
| Host | Linux 6.12.116, iproute2 6.15.0 |
| Run | 2026-12-27, 12:43–15:52 UTC; runner `target/stage73/m2.py`, logs `target/stage73/logs/m2-*.log` (outside Git) |

The "after" `werewolfd` hash is the same as the M1 tool smoke's, which
was built from the same source before it was committed.

## Path-MTU cells (`stage72_mtu.py`)

32 MiB per run, 3 runs per leg. PTB is the number of ICMPv6 Packet Too
Big messages the router sent (M-1280) or dropped (M-BH).

**M-BH (PTB dropped, the black hole)**

| Leg | Before (`fbc7d174`, `20261227T124309Z-mtu`) | After (`b3193a58`, `20261227T130358Z-mtu`) | Expected (D5) | Match |
|---|---|---|---|---|
| S1 encrypted TCP | 0 B received in all runs; reset at 61.6, 61.2, 60.7 s (F2); PTB 14 each | complete, hashes match; 1.23, 1.22, 1.19 s; PTB 0 | complete 3/3 in the P0 range (~1.2 s) | yes |
| S2 QUIC | complete; 0.57, 0.53, 0.56 s; PTB 9 | complete; 0.54, 0.53, 0.53 s; PTB 9 | unchanged, complete | yes |
| PLAIN plain TCP | 0 B received; 120 s outer bound in all runs; PTB 12, 13, 15 | complete, hashes match; 0.34, 0.35, 0.34 s; PTB 0 | stalls before, completes after | yes |

Before the change, the plain-TCP leg ran to the harness bound rather
than being reset at about 60 s: the plain forwarder does not set the
60 s `TCP_USER_TIMEOUT` that encrypted-TCP sessions use.

**M-1280 (PTB delivered)**

| Leg | Before | After | Expected | Match |
|---|---|---|---|---|
| S1 encrypted TCP | complete; 1.21, 1.18, 1.24 s; PTB 1, 0, 0 | complete; 1.25, 1.22, 1.21 s; PTB 0 | complete; TCP PTB 0 | yes |
| S2 QUIC | complete; PTB 9 | complete; PTB 9 | complete | yes |
| PLAIN plain TCP | complete; ~0.35 s; PTB 0 | complete; ~0.34 s; PTB 0 | complete; PTB 0 | yes |

## MSS on live sessions (`ss -ti`)

`target/stage73/mss_check.py` reads `ss -tinH` on port 8443 in both
daemons' namespaces during a 1 GiB S1 transfer.

| Family | Before (`m2-mss-before.json`) | After (`m2-mss-after.json`) | Expected | Match |
|---|---|---|---|---|
| IPv6 | A and B: mss 1428, advmss 1428 | A and B: mss 1208, advmss 1208 | ≤ 1220 on both daemons | yes |
| IPv4 | A and B: 1448 | A and B: 1448 | unchanged, 1448 | yes |

1208 is the 1220 clamp less the 12-byte timestamp option, as in the
survey probe.

## IPv6 TCP regression (`chaos.py --family 6`)

S1 (P0–P9), S3 (P0, P1, P3–P9) and S4 (P0, P2, P3, P5, P7, P8), 3 runs
each, judged against the certified verdicts under the S72-D4a rules.
A harness FAIL stops a pass; the runner resumed at the next cell.

| Results | Cells |
|---|---|
| `20261227T131550Z-network` | S1-P0 … S1-P3 (stopped at S1-P3) |
| `20261227T133156Z-network` | S1-P4 … S3-P3 (stopped at S3-P3) |
| `20261227T140056Z-network` | S3-P4 … S3-P5 (stopped at S3-P5) |
| `20261227T142435Z-network` | S3-P6 … S4-P3 (stopped at S4-P3) |
| `20261227T145445Z-network` | S4-P5 … S4-P8 |

| Cell | Certified | Stage73 | Match |
|---|---|---|---|
| S1-P0–P2, S1-P4–P9 | PASS | PASS 3/3 each | yes |
| S1-P3 | EXCLUDED (P3 limit) | harness FAIL (run 1 crawled to the bound, 420,000 B; runs 2 and 3 reset at 76.6 and 94.5 s) | yes, P3 limit ("crawl") |
| S3-P0, S3-P1, S3-P6–P9 | PASS | PASS 3/3 each | yes |
| S3-P3 | EXCLUDED (P3 limit) | harness FAIL (run 1: TCP hop crawled to the bound, 19,600 B, last echo 106.0 s; runs 2 and 3: TCP hop reset at 5.0 and 6.0 s; QUIC hop complete in all runs) | yes, P3 limit |
| S3-P4 | EXCLUDED (F3) | EXCLUDED, F3 (harness rule), all three runs; TCP hop complete 51.3, 49.9, 50.6 s | yes |
| **S3-P5** | EXCLUDED (F3) | **harness FAIL: TCP hop liveness** (run 2) | **no — [finding](#finding-s3-p5-for-the-owner)** |
| S4-P0, P2, P5, P7, P8 | PASS | PASS 3/3 each | yes |
| S4-P3 | PASS with the accepted S4 limit | harness FAIL (runs 1, 2): 3 of 150 TCP sessions over the 20 s open bound (sessions 1, 45, 32) | yes, accepted limit (Stage72: 4 of 150) |

No crash, downgrade, fence, integrity failure or leak was reported in any
cell.

### Finding: S3-P5, for the owner

S3-P5 is a routed path (A → Y → B) with 200 ± 100 ms of jitter, carrying
2 MiB over a QUIC hop and a TCP hop.

| Run | QUIC hop | TCP hop |
|---|---|---|
| 1 | complete, 112.2 s | complete, 112.4 s |
| 2 | bound, 2,003,296 of 2,097,152 B, last echo 119.1 s (F3 shape) | **bound, 2,049,496 of 2,097,152 B, last echo 119.8 s** |
| 3 | complete, 112.5 s | complete, 112.0 s |

- The TCP hop was still progressing at the bound in run 2, but the F3
  rule (`chaos.py` `f3_progress`, owner rule of 2026-10-28) applies only
  to QUIC hops. So the harness classes the run as a liveness FAIL, and
  the cell as FAIL, not EXCLUDED.
- The TCP hop is slower than in every earlier run of this cell:

  | Run set | TCP hop (s) |
  |---|---|
  | Stage73, IPv6, clamp | 112.4, bound, 112.0 |
  | Stage72, IPv6, no clamp | 78.3, 81.3, 95.9 |
  | Stage69, IPv4 | 79.9, 92.3, 81.7 |
  | Stage32, IPv4 (2026-10-28) | 40.3, 55.0, 70.7 |

- The likely cause is the clamp: about 18 % more segments to carry under
  heavy jitter and reordering. This was **not** tested. No other cell's
  TCP timing moved outside its earlier spread (below).

Options for the owner (none taken here):
1. Accept S3-P5 as a known slowdown under the clamp: record it as a
   limit, and keep the certified verdict EXCLUDED (F3) with this note.
2. Extend the F3 rule to TCP hops in S3 jitter profiles. This is a
   harness-rule change and needs its own owner-reviewed step.
3. A diagnostic, outside certification, to confirm the cause, for
   example S3-P5 TCP hop with and without the clamp on the same seeds.
4. Revisit the clamp value or scope (S73-D3), for example a
   configurable MSS (S73-D3b).

### TCP timings next to Stage72

The harness records timings but does not judge them (Stage32 X3). TCP leg
or TCP hop, seconds per run; `[bytes, s]` means not complete.

| Cell | Stage72 IPv6 (no clamp) | Stage73 IPv6 (clamp) |
|---|---|---|
| S1-P0 | 1.2, 1.2, 1.2 | 1.3, 1.2, 1.2 |
| S1-P1 | 1.8, 2.5, 3.0 | 3.0, 2.2, 1.8 |
| S1-P2 | 52.6, 65.1, 68.0 | 78.0, 68.4, 85.1 |
| S1-P4 | 96.0, 68.3, 63.5 | 65.6, 65.7, 78.3 |
| S1-P5 (2 MiB) | 54.5, 83.4, 76.0 | 70.4, 58.6, 84.5 |
| S1-P6 | 7.4, 6.5, 5.4 | 2.5, 6.5, 5.5 |
| S1-P7 | 1.3, 1.2, 1.3 | 1.3, 1.3, 1.2 |
| S1-P8 | 1.2, 1.3, 1.5 | 1.7, 1.4, 1.5 |
| S1-P9 | 47.0, 47.1, 48.3 | 47.5, 47.1, 47.3 |
| S3-P0 | 1.2, 1.1, 1.2 | 1.2, 1.2, 1.2 |
| S3-P1 | 2.8, 3.6, 2.7 | 2.5, 2.1, 3.8 |
| S3-P4 | 43.8, 51.1, 39.5 | 51.3, 49.9, 50.6 |
| **S3-P5** | 78.3, 81.3, 95.9 | **112.4, [2,049,496 B, 120], 112.0** |
| S3-P6 | 6.4, 7.1, 6.5 | 6.0, 7.1, 6.4 |
| S3-P7 | 1.3, 1.3, 1.3 | 1.3, 1.3, 1.3 |
| S3-P8 | 1.3, 1.8, [3,713,944 B, 1.5] | 2.0, 1.2, 1.7 |
| S3-P9 | 63.8, 65.3, 64.2 | 61.2, 62.5, 62.3 |

S1-P2 is at the slow end (68.4–85.1 s). Stage69's IPv4 runs were 60.7,
65.7 and 78.8 s, so one run is slower than any earlier one. Every other
cell is within the earlier spread. The S3-P8 TCP-hop reset seen in
Stage72 run 3 did not recur.

## IPv4 identity

| Check | Results | Result | Expected | Match |
|---|---|---|---|---|
| Stage32 selection cells (S1:P0, S1:P2, S2:P0, S2:P2, S3:P0, S4:P0, S4:P2, S7:P0, S7:P2) | `20261227T151050Z-network` | PASS 9/9 | 9/9 | yes |
| S8, UDP black hole, IPv4 | `20261227T153943Z-stage67` | PASS 3/3; first blackholed session 0.26 s, the rest ≤ 0.26 s; QUIC again 30.9 s after the heal | PASS | yes |
| S9, UDP delayed, IPv4 | `20261227T154327Z-stage68` | PASS 3/3; 6 sessions over TCP, 0.258–0.26 s; then QUIC, 0.009–0.013 s | PASS | yes |
| S8, IPv6 | `20261227T153332Z-stage67` | PASS 3/3; first 0.259–0.26 s, the rest ≤ 0.261 s; QUIC again 30.9 s after the heal | PASS | yes |
| S9, IPv6 | `20261227T153715Z-stage68` | PASS 3/3; TCP 0.259–0.26 s; then QUIC, 0.010–0.014 s | PASS | yes |
| Unit test: no `TCP_MAXSEG` on IPv4 | M1, `ipv4_dial_is_not_clamped`, `ipv4_and_dual_stack_listeners_are_not_clamped` | pass (also in ci-local below) | pass | yes |

## Gates

| Check | Result |
|---|---|
| `ci-local.sh` full | PASS 15/15 (`target/ci-local/20261227T154554Z`) |
| `cargo audit --deny warnings` | clean, 208 crate dependencies, 1,695 advisories |

## What remains

- The owner's decision on S3-P5.
- M3 closure (`STATUS`, `INDEX`, `CHANGELOG`, `KNOWN_LIMITATIONS`,
  operator docs), on the owner's signal, as in S73-D6. It would also
  record that a dual-stack `[::]` receiver does not cover rc.3 dialers
  (M1, accepted 2026-12-27), and the `tcp_mtu_probing` advice for IPv4.
- rc.4 stays held for the Quinn check on 2027-01-24.
