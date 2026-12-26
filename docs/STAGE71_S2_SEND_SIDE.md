# Stage71 — S2-P3 silent stall: the send side

**Status (2026-12-26): plan fixed; runs not started.** Diagnostic only:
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

Not yet run.
