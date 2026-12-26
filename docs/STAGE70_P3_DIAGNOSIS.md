# Stage70 — Diagnosis of the Stage69 P3 findings 2 and 4

**Status (2026-12-26): runs complete; decided** (Stage69 [closure](STAGE69_CLOSURE.md): findings accepted as the P3 limit). Diagnostic only:
nothing here certifies, reclassifies or changes a verdict, a rule, the
harness or the code.

## Owner decisions (2026-12-26)

On the [Stage69 M1 record](STAGE69_MAIN_READINESS.md) (PR #222, merged):

- **Finding 1 (S1-P3, encrypted TCP crawled to the bound): accepted** as
  the documented P3 limit ("end early or crawl").
- **Findings 2 (S2-P3) and 4 (S4-P3): diagnose.**
- Finding 3 (S3-P3 better than certified) needs no decision.

## Questions

- **Q2a.** Does the S2-P3 silent stall (QUIC: no echo for the last 30 s
  or more of the 120 s bound, and no reset) also happen on the frozen
  rc.3 binary, and how often on each build?
- **Q2b.** In a stall, where is the data: in A's local socket (the
  client to Fang leg), in flight on the QUIC connection (packets on A's
  link, each direction), or at B (the target connection to the echo)?
- **Q4a.** Does an S4-P3 encrypted-TCP session that does not end within
  the 20 s open bound also happen on rc.3, and how often on each build?
- **Q4b.** For such a session, which phase took the time: TCP connect,
  TLS, the challenge, OPEN and ACK, or the 1 KiB echo after the ACK?

## Method (fixed before any run)

- Tool: `tests/integration/stage70_p3_diag.py`, committed with this plan.
  It reuses the Stage32 sandbox and the cells' exact workloads (seeds
  3010, 3020, 3030; S2: 32 MiB QUIC Fang, 120 s bound; S4: 50 QUIC then
  50 encrypted-TCP sessions of a 1 KiB echo, 20 s bound; P3 on A's link;
  35 s settle). The harness is unchanged between rc.3 and `main`.
- Added: a header-only capture of A's link per run, `ss -tniH` on A and B
  every 0.5 s, and for S4 every session's outcome and wall-clock times.
- Builds, alternated round by round (main, rc3, main, …):
  - `main`: `werewolfd` `fbc7d174…1673`, `werewolfctl` `79a63263…d2f2`
    (Stage69 M1);
  - `rc3`: the frozen archive's `werewolfd` `c99f9cac…d84c`,
    `werewolfctl` `fc1cc8ae…f1d9`.
- Rounds: S2 20 (10 per build, 30 runs each); S4 20 (10 per build, 30
  runs, 1,500 encrypted-TCP sessions each).
- Classes:
  - S2 run: COMPLETE; EARLY_END (an error before the bound); CRAWL (at
    the bound, an echo in the final 30 s); SILENT_STALL (at the bound,
    no echo in the final 30 s, or none at all).
  - S4 session: OVER (not ended within 20 s); LONG (ended after more
    than 15 s); ordinary.
- Reading: counts per build are reported as they are. With these
  sample sizes a difference between builds is only called a difference
  if one build shows the class and the other shows none; otherwise the
  rates are reported without a comparison claim (Stage38: no validated
  comparative method at these sizes).

## Results

### Runs

- Tool commit `3010c64`, clean tree. Builds as above (the hashes are in
  each result directory's `provenance.json`).
- S2: `target/stage70/results/20261226T081409Z-s2`, 08:14 to 10:12 UTC,
  20 rounds. S4: `target/stage70/results/20261226T101248Z-s4`, 10:12 to
  13:18 UTC, 20 rounds. Every planned round and run completed; outside
  Git.
- A first S2 attempt (`aborted-20261226T080226Z-s2`) was stopped in its
  first round before any result was read, because the capture could not
  be read back (`tcpdump -r` inside the sandbox needs `-Z root`). The fix
  is `3010c64`; that attempt's data is not used.
- Both daemons were alive after every one of the 120 runs. Every
  completed transfer and session matched its hash. The tool records the
  settle samples but does not apply the leak margins, so this record
  makes no leak claim.

### Q2a — S2 silent stall, per build

| Build | Runs | COMPLETE | EARLY_END | CRAWL | SILENT_STALL |
|---|---|---|---|---|---|
| `main` | 30 | 0 | 20 | 6 | **4** |
| `rc3` | 30 | 0 | 22 | 8 | **0** |

Under the reading rule fixed before the runs, this **is a difference**:
`main` shows SILENT_STALL and `rc3` shows none. The four are round 11
seed 3020, round 13 seeds 3020 and 3030, and round 17 seed 3010.

Recorded next to it, not as a reclassification: the silence itself
(from the last echo to the end of the run, whether a reset or the bound)
is not new. In EARLY_END runs it exceeded 45 s on both builds:

| Build | Silences over 45 s (s) | How they ended |
|---|---|---|
| `main` | 46.0, 49.4, 51.8, 59.9, 61.3, 64.4 | reset |
| `main` | 47.1, 48.1, 70.8, 80.1 | the 120 s bound (the 4 SILENT_STALL) |
| `rc3` | 48.2, 48.3, 49.5, 61.9, 68.0, 76.0 | reset |

`rc3`'s 76.0 s silence started at 11.3 s and ended with a reset at
87.3 s; the four `main` stalls started at 39.9–72.9 s, so their silences
reached the bound first. With these sizes the data cannot tell whether
`main` really stalls more often, or whether its long silences just
started later. Both builds show silences much longer than the 30 s idle
timeout before a reset. RFC 9000 §10.1 says the idle period is at least
three probe timeouts, and the probe timeout grows under loss, which
would allow this. That is consistent with the data, not shown by it.

Since rc.3 the only change on the S2 path is Stage68 M2 splitting
`quic_fang::connect_v3_on` into dial and `open_v3_on`, with the same
steps, plus Tokio 1.52.3 → 1.53.4. Quinn is the same version in both
lock files.

### Q2b — where the data is in a stall

From the capture on A's link and `ss` on A and B, in all four stalls:

- **Data is held at both ends, not lost.** Client data waited unread in
  A's Fang socket (Recv-Q up to 3.46 MB), and in one stall the echo's
  reply waited unread in B's target socket (Recv-Q 366,323 bytes). The
  local TCP legs stayed `ESTAB` to the bound.
- **On the QUIC connection**, after the last echo, A's link carried no
  outbound packet for 32 to 70 s: none at all after 49.6 s in round 11,
  58.6 s in round 13 seed 3020, and 71.9 s in round 13 seed 3030. In
  round 17 A sent probes of 46 and 33 bytes up to 87.7 s. Meanwhile B's
  probes of 32 to 54 bytes, or a resent 2,400-byte datagram, still
  reached A at growing intervals of about 1, 3, 5 and 10 s (exponential
  probe backoff). The last one arrived between 76 and 95 s.
- **Limit of the method:** the capture is on A's interface after A's
  netem qdisc, so a packet A sent that netem dropped never appears in
  it. "No outbound packet on A's link" cannot separate *A sent nothing*
  from *everything A sent was dropped*. Netem is on A's egress and on
  the router's egress towards A (`ra`), both P3. Its Gilbert-Elliott
  state changes per packet, not per second, so when traffic is sparse a
  loss burst lasts many seconds.

### Q4a — S4 sessions over the 20 s bound, per build

1,500 sessions per transport and build (30 runs × 50):

| Build | Transport | OVER | LONG | Ended within 15 s with an error |
|---|---|---|---|---|
| `main` | encrypted TCP | 19 | 13 | 47 |
| `rc3` | encrypted TCP | 21 | 13 | 34 |
| `main` | QUIC | 2 | 1 | 85 |
| `rc3` | QUIC | 0 | 4 | 76 |

- **Encrypted TCP, finding 4's class, is on both builds** (19 against
  21). Finding 4 is not new since rc.3.
- QUIC OVER is 2 against 0. Under the reading rule that is a difference
  between builds; it is two sessions in 1,500, and `rc3` has more LONG
  QUIC sessions (4 against 1).

### Q4b — which phase took the time (encrypted TCP)

Each OVER or LONG session's own TCP connections are those whose SYN fell
in its window. The phase is where the connection went silent: the TLS
and OPEN contents are encrypted, so this reads bytes and flags, not
messages.

| Phase where the session waited | `main` OVER | `rc3` OVER | `main` LONG | `rc3` LONG |
|---|---|---|---|---|
| A had sent ≥ 1.9 KB on the connection (where an ordinary session has sent its OPEN and the 1 KiB); no echo arrived | 11 | 13 | 1 | 1 |
| Echo fully received; the close (B's last segment and FIN) did not arrive | 5 | 4 | — | — |
| Echo received, late (after 15 s) | — | — | 6 | 2 |
| Encrypted setup, before A's OPEN data | 2 | 4 | 4 | 6 |
| Several connections (the F1 retry before the challenge; SYN retransmissions of 2–4 s in some) | 1 | 0 | 2 | 4 |

The pattern is the same on both builds. In every case the connection
goes silent on the wire after a segment is lost in a P3 burst, until
TCP's retransmission backoff (0.2 s doubling) gets one through, which
can take more than 20 s. One example: B's reply in round 1 seed 3010
session 4 next reached A at 54.6 s. Most OVER sessions are past the
OPEN, so the session was established and its data was waiting on
retransmission. This matches the reading suggested in Stage69 M1.

### Reading for the owner

- **Finding 4 (S4-P3): same on rc.3.** The cause seen is TCP
  retransmission backoff under burst loss, at every phase of the
  session. The evidence supports accepting it as the P3 limit applied to
  S4. That decision is the owner's.
- **Finding 2 (S2-P3): the pre-fixed rule finds a difference** (4
  silent stalls on `main`, 0 on rc.3, 30 runs each). Long silences
  without a reset are on both builds, and the data stays held at both
  ends. Whether the stall itself is a `main` regression is not
  established. That needs the outbound side before netem: a capture of
  the QUIC socket's sends, or on the far side of the veth, plus `tc -s`
  drop counters. It would be a further diagnostic stage, with its own
  fixed plan. A code change would need its own owner-reviewed stage.
- Nothing here changes a verdict, a rule, the harness or the code.
