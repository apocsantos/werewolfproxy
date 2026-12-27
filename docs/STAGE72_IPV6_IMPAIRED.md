# Stage72 M2 — IPv6 under the Stage32 impairments

**Owner decisions (2026-12-27):** the owner merged this record (#228) and accepted both notes under [For the owner](#for-the-owner) as matches. Stage72 is [closed](STAGE72_CLOSURE.md). The text below is M2 as merged.

**Reading: every IPv6 cell matches its certified IPv4 verdict under
S72-D4a. No new finding.** No daemon exited, every completed transfer's
hashes matched, no plain-TCP downgrade, every fence held, and every run
was within the leak margins after the settle. Two cells reached their
verdict through an accepted limit in a different shape or at a different
rate from Stage69. They are set out under [For the owner](#for-the-owner)
so that the owner can call either one a finding instead.

This is the M2 record of the [Stage72 survey](STAGE72_IPV6_IMPAIRED_SURVEY.md)
(decisions S72-D0a–D6, accepted 2026-12-26), using the harness from
[M1](STAGE72_M1_HARNESS.md). It is not an rc.4 audit.

## Build

- Commit `773aadc` (`main` after #227). The tree was clean before and
  after the sweep (`m2-status-before.txt` and `m2-status-after.txt` are
  identical). No code reached `main` during the sweep.
- Release `werewolfd`
  `fbc7d174911633e3af3ddcd3dc3fcbd2dad55023f12df39a5e14dfd420881673`
  and `werewolfctl`
  `79a632638108f229862d91c5d9c50d6cf064938cf0343a45cf7b4a8dfa53d2f2`,
  the Stage69 binaries (S72-D5a). Every network segment, S8, S9 and the
  MTU cells recorded this commit and these hashes in their provenance,
  and `family: 6` in `host.json` or `summary.json`.
- **Deviation:** the Stage44 tool builds and runs the debug lab binary
  from the same commit (`target/stage1-lab`, `werewolfd`
  `1368a45b6ffd383a627b0849c37ad6b5ce3e2b067a4ad867e6574ca7fd0a54f3`),
  as it did in Stage44 and Stage46. It was not switched to the release
  build.
- The run went from 2026-12-26 20:31 UTC to 23:51 UTC. Evidence is under
  `target/stage72/logs/m2-*.log`, `target/stage72/results/` and
  `target/stage32-chaos/results/` (stamps below), outside Git.

## Network matrix over IPv6

There are 46 cells × 3 runs; S3-P2 was not run (S72-D2a). Each link
carries only a ULA `/64` (`fd32:0:0:N::2`, router `::1`), with no IPv4.
The harness stops at any FAIL. As in Stage69, the runner resumed at the
next cell each time, with `--cells` over the remaining list. The
resumed segments lost only the P0 times (S1 1.22 s, S2 0.53 s, S3
1.20 s), so their bounds stayed at the 120 s floor either way. The
matrix took 3.0 hours. Stage69's matrix also took 3.0 hours (21:32 to
00:33 UTC). The survey's "about 5.6 hours" was the whole Stage69 run,
not its matrix.

| Segment | Cells |
|---|---|
| `20261226T203139Z-network` | S1-P0 … S1-P3 (stopped at S1-P3) |
| `20261226T204711Z-network` | S1-P4 … S2-P3 (stopped at S2-P3) |
| `20261226T212036Z-network` | S2-P4 (stopped, as certified) |
| `20261226T212825Z-network` | S2-P5 … S4-P3 (stopped at S4-P3) |
| `20261226T224423Z-network` | S4-P5 … S7-P3 |

The segment boundaries are the same as Stage69's.

| Cells | Certified (IPv4) | IPv6 | Match |
|---|---|---|---|
| S1-P0–P2, P4–P9 | PASS | PASS 3/3 each | yes |
| S1-P3 | EXCLUDED (P3 limit) | harness FAIL (runs 1, 3: crawled to the bound) | yes, P3 limit ("crawl") |
| S2-P0–P2, P5–P9 | PASS | PASS 3/3 each | yes |
| S2-P3 | EXCLUDED (P3 limit) | harness FAIL (runs 1, 2: crawled to the bound) | yes, P3 limit ("crawl"); see [note 1](#for-the-owner) |
| S2-P4 | EXCLUDED, F3 (harness FAIL at the bound while progressing) | harness FAIL, all three runs at the bound, progressing | yes |
| S3-P0, P1, P6–P9 | PASS | PASS 3/3 each | yes |
| S3-P2 | EXCLUDED (Stage34) | not run | — |
| S3-P3 | EXCLUDED (P3 limit) | PASS 3/3 (QUIC hop complete; TCP hop reset early) | yes, P3 limit ("end early") |
| S3-P4, S3-P5 | EXCLUDED, F3 | EXCLUDED, F3 (harness rule), all three runs | yes |
| S4-P0, P2, P5, P7, P8 | PASS | PASS 3/3 each | yes |
| S4-P3 | PASS, with the accepted S4 limit | harness FAIL (all three runs: 4 TCP sessions over the 20 s open bound) | yes, accepted limit; see [note 2](#for-the-owner) |
| S5 (5 cells), S6 (3), S7 (3) | PASS | PASS 3/3 each | yes |

All 46 cells match. There were no kernel-tail runs (`kernel_tail_runs`
0 in every cell that records it).

### Burst-loss (P3) cells, raw

P3 is `loss gemodel 5% 15% 75% 0%`. The P3 decision of 2026-10-28
([Stage32 spec](STAGE32_ROBUSTNESS_SPEC.md)) says that under burst loss,
transfers do not reliably complete on any transport: "sessions end early
or crawl".

| Cell | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| S1-P3 (32 MiB, encrypted TCP) | at the bound, 163,800 B echoed, last echo 117.4 s | reset at 63.0 s, 56,000 B | at the bound, 495,800 B, last echo 98.7 s |
| S2-P3 (32 MiB, QUIC) | at the bound, 9,261,240 B, last echo 106.8 s | at the bound, 8,757,880 B, last echo 117.0 s | reset at 35.5 s, 1,830,450 B, last echo 5.1 s |
| S3-P3 QUIC hop (32 KiB) | complete, 60.9 s | complete, 2.4 s | complete, 38.1 s |
| S3-P3 TCP hop (32 KiB) | reset at 17.9 s, nothing echoed | reset at 5.4 s, nothing echoed | reset at 5.0 s, nothing echoed |
| S4-P3 TCP (50 opens, 1 KiB each) | 49 complete, 1 over 20 s (session 17) | 47 complete, 2 resets; sessions 25, 32 over 20 s | 48 complete, 2 resets; session 49 over 20 s |
| S4-P3 QUIC (50 opens) | 45 complete, 5 resets | 49 complete, 1 reset | 47 complete, 3 resets |

All echoes were in order, and no data was corrupted. None of these was
rerun or reclassified (Stage38).

### Other raw observations

- **S3-P8, run 3, TCP hop.** The run was under `corrupt 1%`. The TCP hop
  was reset at 1.5 s after 3,713,944 of 16,777,216 bytes. The cell is
  PASS under the harness rule: the session ended within the bound, and
  no corrupted byte was delivered. In Stage69 on IPv4, all three TCP
  hops completed. The cause was not established.
- **Stage69's S3-P3 record.** Stage69's finding 3 says the S3-P3 TCP hop
  completed with matching hashes. The raw Stage69 cell
  (`20261225T222755Z-network/cells/S3-P3.json`) shows the TCP hop reset
  in all three runs (11.2 KB, 0 B and 19.6 KB echoed). Only the QUIC
  hop completed, in runs 2 and 3. The harness passes a reset within the
  bound, so the verdict stands, but the record's sentence is wrong. It
  is noted here for M3 to correct; this PR does not change that record.

### Timings next to Stage69

The harness records timings but does not judge them (Stage32 X3).

| Cell | IPv6 (s per run, or bytes at the bound) | Stage69, IPv4 |
|---|---|---|
| S1-P0 | 1.21, 1.17, 1.22 | 1.27 |
| S2-P0 | 0.51, 0.53, 0.53 | 0.53 |
| S1-P2 | 52.6, 65.1, 68.0 | 78.8, 65.7, 60.7 |
| S1-P5 (2 MiB) | 54.5, 83.4, 76.0 | 69.2, 103.2, 58.6 |
| S1-P9 | 47.0, 47.1, 48.3 | 46.0, 49.9, 49.4 |
| S2-P4 echoed at the bound | 17.7, 19.8, 19.6 MB | 18.9, 19.1, 19.5 MB |
| S3-P4 QUIC hop echoed at the bound | 8.4, 8.4, 8.5 MB | 8.2, 8.2, 8.4 MB |
| S3-P5 QUIC hop at the bound | 2.08, 1.99, 1.95 MB of 2.10 | 1.90, 1.95, 2.02 MB |
| S3-P5 TCP hop | 78.3, 81.3, 95.9 | 79.9, 92.3, 81.7 |

Every timing is within the spread of its IPv4 counterpart.

## S8 and S9 over IPv6

The UDP-only impairment used the IPv6 classifier on both ends
(`protocol ipv6 … match ip6 protocol 17 0xff`, recorded in `s8.json`).

| Cell | Result | IPv6 | Stage68 M3, IPv4 |
|---|---|---|---|
| S8, UDP black hole, fallback and return (`20261226T233231Z-stage67`) | **PASS 3/3** | first blackholed session 0.259, 0.258 and 0.259 s, the others at most 0.26 s; QUIC again 30.9 s after the heal (28 s of the window left) | first 0.256–0.259 s, max 0.26 s; 30.9 s |
| S9, UDP delayed, race (`20261226T233614Z-stage68`) | **PASS 3/3** | 6 sessions over TCP, 0.257–0.260 s each; then 3 over QUIC, 0.011–0.014 s each | 0.258–0.261 s; 0.010–0.015 s |

## Stage44 scenarios, 3 rounds

`tools/stage44/ipv6.py` ran three times on `lo` with ULA addresses and
no netem (`target/stage72/results/m2-ipv6-r{1,2,3}.json`). It used the
debug build ([Build](#build)). All 13 scenarios gave the same result in
every round, and both daemons were alive at the end of every scenario
that checks.

| Scenario | Each of 3 rounds |
|---|---|
| `fang:quic`, `fang:tcp`, `fang:tcp-plain` | open 0, listening, echo, 1 MiB both ways |
| `discovery:quic`, `discovery:tcp` | advertise 0, refresh 0 |
| `sync:quic`, `sync:tcp` | sync 0, B's head at 1 |
| `routed:quic`, `routed:tcp` | open 0, listening, echo, 1 MiB both ways |
| `dualstack` | IPv6 and IPv4, QUIC and TCP: all four open, listen and echo |
| `share:tcp`, `share:tcp-plain` | flood held at 16 for one source and 0 for the other three in the `/64`; the legitimate client was served before, during and after |
| `cli` | `::1` and `[::1]` bind spellings both open and echo |

This matches Stage44 M3 and Stage46 M3 (one round each).

## Path-MTU cells (informational)

`target/stage72/results/20261226T234126Z-mtu`, S72-D3a. A's link was at
MTU 1280 on both ends (`va`, `ra`). A's default route advertised MSS
1440 (`advmss 1440`), so B learned the limit only from the path. Each
leg ran 32 MiB with the 120 s bound. These cells have no certified
verdict, so they are outcomes, not PASS or FAIL.

| Cell | S1, encrypted TCP | S2, QUIC |
|---|---|---|
| **M-1280** (PTB allowed) | complete, hashes match: 1.17, 1.16, 1.16 s; PTB sent 1, 0, 0 | complete, hashes match: 0.55, 0.54, 0.53 s; PTB sent 9, 9, 9 |
| **M-BH** (PTB dropped in `r`) | **did not complete**: reset at 63.1, 60.7 and 60.7 s, nothing echoed; PTB dropped 14, 13, 14 | complete, hashes match: 0.53, 0.53, 0.54 s; PTB dropped 9, 9, 9 |

- **M-1280.** Both transports completed at their P0 speed. TCP needed
  one PTB, in run 1 only. This is consistent with the kernel caching the
  path MTU for the later runs (`mtu_expires` defaults to 600 s); that
  was not checked. QUIC drew 9 PTB per run, from its MTU discovery
  probes above 1280.
- **M-BH.** This is the expected path-MTU black hole (S72-D3a). Encrypted
  TCP stalled on its first full-size segments; `tcp_mtu_probing` is 0.
  The 60 s liveness policy (F2, `TCP_USER_TIMEOUT`) then reset it.
  It did not hang. QUIC completed: its 1,200-byte packets fit, and
  its probes, whose PTB messages were dropped, were simply lost.
- In both cells, both daemons were alive after every run's settle,
  with 16 fds and 5 threads each (baseline: 16 fds, 6 threads).
- **For the owner:** an encrypted-TCP or plain-TCP Fang across an IPv6
  path that drops PTB fails after 60 s. The survey said such a stall
  would be recorded as a limit, not fixed in Stage72. A Fang listed as
  `quic,tcp` would use QUIC there. Whether to document this in
  `KNOWN_LIMITATIONS` is an M3 decision.

## For the owner

1. **S2-P3 crawled instead of going silent.** Stage69's finding 2 and
   its accepted limit are about a QUIC session silent to the bound. Here,
   runs 1 and 2 kept echoing until 106.8 s and 117.0 s (9.3 MB and
   8.8 MB), and neither went silent for more than 30 s. The 2026-10-28
   P3 decision covers a crawl on any transport, so this reads as a
   match. A QUIC crawl at S2-P3 is not new to IPv6: Stage71 classed 7
   of 30 runs on `main` (and 6 of 30 on rc.3) as a crawl.
2. **S4-P3: 4 of 150 TCP sessions over the 20 s open bound.** The
   accepted limit is a session that has opened and then takes more than
   20 s to finish its 1 KiB echo, because of TCP retransmission backoff.
   Stage70 measured 19 of 1,500 on `main` and 21 of 1,500 on rc.3.
   Stage69's sweep measured 1 of 150.
   - The rate here is higher (2.7 % against 1.3 %), but three runs
     cannot separate it from Stage70's. A one-sided Fisher test against
     main's 19 of 1,500 gives p ≈ 0.15.
   - As in Stage69, the harness does not record whether these sessions
     had opened, so the shape is assumed, not shown.

   This reads as a match under the accepted limit. If the owner wants
   the rate or the phase established over IPv6, that would be its own
   stage, for example Stage70's session-phase A/B with `--family 6`.

## Not run

- S3-P2 (S72-D2a) and the time campaign (T1/T2, S72-D2a).
- A real IPv6 network: router advertisements, SLAAC and a WAN.
- Link-local peers, which the Target Policy refuses, and NAT64/DNS64.
