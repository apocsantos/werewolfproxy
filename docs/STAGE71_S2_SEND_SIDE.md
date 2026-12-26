# Stage71 — S2-P3 silent stall: the send side

**Status (2026-12-26): runs complete; decided** (Stage69 [closure](STAGE69_CLOSURE.md): findings accepted as the P3 limit). Diagnostic only:
nothing here certifies, reclassifies or changes a verdict, a rule, the
harness or the code.

## Owner decisions (2026-12-26)

On the [Stage70 record](STAGE70_P3_DIAGNOSIS.md) (PR #223, merged):

- **Finding 4 (S4-P3): accepted** as the P3 limit applied to S4: TCP
  retransmission backoff under burst loss, the same on rc.3. It is
  recorded in `KNOWN_LIMITATIONS` at the Stage69 M2 closure.
- **Finding 2 (S2-P3): diagnose further.** This stage.

## What Stage70 left open

In each of the four `main` silent stalls, A's link showed no outbound
QUIC packet for 32 to 70 s, while B's probes still reached A. That
capture was on A's interface after A's netem qdisc. A check in a sandbox
(2026-12-26) confirmed the placement: 100 datagrams sent, 53 dropped by
netem, 52 captured. So Stage70 cannot tell *A's daemon sent nothing*
from *everything A sent was dropped*. It also saw nothing on B's side of
the router.

## Questions

- **Q1.** During a long silence, does A's daemon hand QUIC datagrams to
  the kernel, and how many of them does A's netem drop?
- **Q2.** Does B's daemon send during the silence, how many of its
  datagrams does the router's netem towards A (`ra`) drop, and how many
  reach A's socket?
- **Q3.** Is either daemon not reading its UDP socket, which would show
  as a receive queue or socket drops?
- **Q4.** How often does a silent stall happen on each build in these
  runs? This is reported as in Stage70.

## Method (fixed before any run)

- Tool: `tests/integration/stage71_s2_send_side.py`, committed with this
  plan. It runs the S2-P3 workload exactly as Stage70 did: seeds 3010,
  3020 and 3030, a 32 MiB QUIC Fang, the 120 s bound, P3 on both netem
  ends of A's link, and the 35 s settle. It reuses Stage70's classes and
  packet counts.
- Added instrumentation, all inside the sandbox and none of it in the
  daemons:
  - nftables counters in A and B on the QUIC datagrams to and from port
    8443. The output hook counts before any qdisc and the input hook
    counts what the host received.
  - `tc -s` sent and dropped counters on `va` (A's egress) and `ra` (the
    router's egress towards A).
  - A second header-only capture, on B's link `vb`, which has no netem.
  - `ss -uanmiH` (UDP sockets, memory and drops) and `ss -tniH` on A and
    B.
  - Everything is sampled every 0.5 s. The cost is one more capture and
    a few `nsenter` calls per sample. The daemons, their flags and their
    environment are unchanged.
- Builds: `main` and the frozen rc.3, the same binaries as Stage70,
  alternated round by round (main, rc3, main, …).
- Rounds: 20 (10 per build, 30 runs each).
- Before the 20 rounds, one smoke round on `main` checks that every
  counter and capture is read back. Its data is not used and is kept
  apart. If the smoke round shows a tool fault, the tool is fixed and
  committed before the 20 rounds start, and the fix is recorded here.
- Classes as in Stage70: COMPLETE, EARLY_END, CRAWL and SILENT_STALL.
  Also, any run with **LONG_SILENCE**: at least 30 s from its last echo
  (or its start) to its end, whatever its class. Every LONG_SILENCE run
  of either build is analysed, not only the stalls.
- Each LONG_SILENCE run gets its counter increases over the silence,
  from 1 s after the last echo to the end of the run:
  `a_out`, `a_in`, `b_out` and `b_in` (nftables), plus `va` and `ra` sent
  and dropped. One summary label is fixed in advance. It uses only
  whether each nftables count is zero:
  - **A_QUIET:** `a_out` is 0 while `a_in` is above 0. A's host received
    QUIC datagrams and A's daemon sent none.
  - **NET_DROP:** `a_out` is above 0 and `b_in` is 0 (nothing A sent
    reached B's host), or `b_out` is above 0 and `a_in` is 0 (nothing B
    sent reached A's host), and A_QUIET does not hold.
  - **MIXED:** anything else. The counts are reported as they are.

  The `va` and `ra` counters are recorded and reported but not used in
  the labels. They count every packet on the link, not only QUIC. Also,
  the nftables output count is per packet the host's IP layer sees, so
  a batched (GSO) send counts once and the counts on the two sides are
  not comparable one for one.
  Q3 is read from the UDP sockets' `Recv-Q` and `skmem` drop field in
  the same window.
- Reading: counts and labels per run are reported as they are. The
  build comparison rule is Stage70's: a difference between builds is
  only claimed when one build shows the class and the other none.
  Otherwise no comparison is claimed (Stage38).

## Smoke round (2026-12-26)

`target/stage71/results/smoke-20261226T133455Z-s2`, one round on `main`,
before the 20 rounds. Every counter, both captures and the UDP and TCP
socket samples were read back for all three runs. This data is not used.

It showed one fault in this plan, not in the tool. The first version of
the labels compared `va_dropped` with `a_out`, which does not hold:
- `va` counts every packet on the link, so in one run it counted
  12 dropped against 6 QUIC sends;
- nftables counts a GSO send once (about 7.6 KB per packet on average).

The labels were changed to the zero or non-zero form above before the 20
rounds started. The tool is unchanged.

## Results

### Runs

- Tool commit `a6b20f3`, clean tree. Builds: the Stage70 binaries
  (`main` `werewolfd` `fbc7d174…1673`, rc.3 `werewolfd` `c99f9cac…d84c`;
  hashes in `provenance.json`).
- `target/stage71/results/20261226T134030Z-s2`, 13:40 to 15:39 UTC, 20
  rounds, 60 runs. Every planned round and run completed; outside Git.
  The smoke round is not part of these counts.
- Both daemons were alive after every run. No run completed its 32 MiB,
  so there is no hash claim; as in Stage70 the settle samples are
  recorded but the leak margins are not applied, so no leak claim.

### Q4 — classes per build

| Build | Runs | COMPLETE | EARLY_END | CRAWL | SILENT_STALL |
|---|---|---|---|---|---|
| `main` | 30 | 0 | 22 | 7 | **1** |
| `rc3` | 30 | 0 | 23 | 6 | **1** |

Both builds show SILENT_STALL (`main` round 11 seed 3030; rc3 round 4
seed 3010). Under the reading rule no difference between builds is
claimed. Stage70's 4 against 0 is not repeated in this data.

### Q1 and Q2 — labels on the LONG_SILENCE runs

| Build | LONG_SILENCE runs | A_QUIET | NET_DROP | MIXED |
|---|---|---|---|---|
| `main` | 21 (20 EARLY_END, 1 SILENT_STALL) | 0 | 14 | 7 (incl. the stall) |
| `rc3` | 24 (23 EARLY_END, 1 SILENT_STALL) | 0 | 19 | 5 (incl. the stall) |

- **A_QUIET: none of 45.** In every long silence on either build, A's
  daemon handed QUIC datagrams to the kernel (`a_out` 1 to 20 over the
  silence).
- **NET_DROP: 33 of 45.** Everything one side sent in the silence was
  lost before the other host.
- **MIXED: 12 of 45.** Some datagrams got through in both directions;
  the counts are in the per-run log (`target/stage71/logs/s2.log`).

The two stalls, from the counters and both captures (`va` is after A's
netem, `vb` is B's link with no netem):

- **rc3 round 4 seed 3010** (last echo 50.6 s, `a_out` 20, `a_in` 3,
  `b_out` 8, `b_in` 15). B resent 2,400-byte datagrams at 51.1, 51.6,
  52.7, 54.8 and 59.2 s, and larger sends (5,808 and 11,616 bytes) at
  61.0 and 71.6 s. Only three of them reached A (the 2,400-byte ones at
  51.1, 51.6 and 71.6 s); the router's netem dropped the rest. A's sends reached B: probes at 61.0, 71.5,
  74.9 and 78.3 s and a burst of 2,400-byte data datagrams at
  71.7–73.2 s. B's next sends came at 80.9 and 99.4 s. Loss in both
  directions, with growing gaps between attempts.
- **`main` round 11 seed 3030** (last echo 53.2 s, `a_out` 5, `a_in` 5,
  `b_out` 5, `b_in` 1). A's 2,400-byte datagram at 58.7 s reached B. B's
  probes at 58.7, 63.3 and 83.4 s reached A. A's four later sends (by
  `a_out` up to 93.0 s) were all dropped by A's netem (`va` dropped +4 at
  the same samples). Nothing moved after 93.0 s until the bound.

### Q3 — UDP socket queues

On both builds, in every LONG_SILENCE window, the QUIC sockets of A and
B had a receive queue of 0 and no `skmem` drops. A's send queue briefly
showed 3,360 bytes in 7 runs (4 `main`, 3 rc3). Neither daemon stopped
reading its socket.

### Reading for the owner

- **The silent stall happens on rc.3 too** (1 against 1 in 30 runs
  each). The Stage70 difference does not hold here, and under Stage38
  neither result is a rate comparison.
- **A's daemon does not go quiet.** In all 45 long silences, A sent; what
  it sent, and what B sent, was lost in P3 bursts or spaced out by
  probe backoff. In both stalls this is seen directly on the captures
  and counters. Neither daemon stopped reading its socket.
- The evidence supports reading finding 2 as the documented P3 limit
  ("end early or crawl", here: a silence that reaches the bound before
  the idle timeout fires), the same on rc.3, not a `main` regression.
  Accepting it is the owner's decision.
- Nothing here changes a verdict, a rule, the harness or the code.
