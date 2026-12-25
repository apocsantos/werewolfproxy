# Stage68 M1 — Measurement

**Status (2026-12-25): M1 COMPLETE. No receiver change is needed.** These
are the measurements set out in S68-D8 of the accepted
[survey](STAGE68_TRANSPORT_RACE_SURVEY.md), taken on unchanged code. M1
adds a test harness only; no daemon code changed.

**Build:** `main` at `f3afbab` plus the harness commits, ending at
`6c25437`, with a clean tree. `werewolfd`
`c56b85f7c1d65a2d49b413c2a0240ddc23f605489f40ecd93d3178ba94b1791f`
is the same binary as in the Stage67 M2 and M3 runs.
**Results:** `target/stage32-chaos/results/20261225T091507Z-stage68/m1.json`.
**Harness:** `tests/integration/stage68_race.py`, run in a Stage32
sandbox (`unshare -rmnp`). Its helpers are:
- `stage68_preopen.py`, used for TCP;
- `tests/stage68_preopen_quic`, used for QUIC. It is a quinn client with
  Werewolf's own initiator settings: no ALPN, and the IP address as the
  server name. It sits outside the product workspace.

OpenSSL's QUIC client was tried first and rejected. It closes the
connection itself when the server selects no ALPN, so it cannot stand in
for a lost race.

## Part A — The cost Stage68 removes

A `quic,tcp` Fang ran from A to B. Three baseline sessions went over
QUIC. Then UDP was blackholed on A's link (netem `loss 100%`, UDP only),
and a 1 KiB echo session ran every 2 s for 115 s.

| Session start (s after blackhole) | Time | Via | Cause |
|---|---|---|---|
| 0.0 | **5.008 s** | TCP | first connection: QUIC dial deadline, then TCP |
| 35.9 | **5.010 s** | TCP | probe at the end of the 30 s window |
| 102.5 | **5.010 s** | TCP | probe at the end of the 60 s window |
| the other 46 | ≤ 0.008 s | TCP | inside a window, QUIC skipped |

All 49 sessions completed intact. This matches Stage67 exactly: the
first connection, and each probe while UDP stays blocked, waits 5 s.
The window doubles from 30 s to 60 s. `fang list` ended with
`using tcp` and sessions `quic 3, tcp 49`.

## Part B — What a lost race leaves on the receiver

From A's namespace, connections to B's receiver completed TLS 1.3 and
sent no OPEN. This is the shape a Stage68 loser would have.

| Case | Encrypted TCP | QUIC |
|---|---|---|
| **B1:** 20 in a row, each closed as soon as TLS completes | TLS 20/20; B's fds 16 → 16 one second later; B logged **nothing** | TLS 20/20 (closed with code `0x575703`); B's fds 16 → 16; B logged **nothing** |
| **B2:** one held open, sending nothing | B sent its challenge (187 bytes), then **closed at 5.007 s** | **B closed it at 5.004 s** with the Werewolf reject code |
| **B3:** 16 held at once (the per-peer handshake limit), with an ordinary session started 1.5 s in over a QUIC and a TCP Fang | B's fds 16 → 32 while held (one each), back to 16 after; all 16 closed by B at 5.006–5.043 s | B's fds unchanged (one shared UDP socket); all 16 closed by B at 5.003–5.023 s |
| Ordinary sessions during B3 | QUIC 0.015 s, TCP 0.007 s: both intact | QUIC 0.012 s, TCP 0.007 s: both intact |

After the 35 s settle, A and B were alive with 16 fds and 5 threads each,
within the Stage32 leak margins. Neither daemon logged anything for the
pre-open connections. The Fangs on A recorded no failures.

## Findings

1. **The cost is as predicted.** Each blocked-UDP probe costs one client
   5.0 s. A 250 ms race (S68-D2a) would bring that to about the TCP
   setup time plus 250 ms.
2. **A connection closed before OPEN is invisible and cheap to the
   receiver.**
   - It writes no log line and no health record.
   - Nothing reaches the target.
   - It is released at once when closed (B1).
   - A held one is closed by the receiver's existing first-message
     deadline (`READ_WINDOW`, 5 s) on both transports (B2).
3. **Held connections did not crowd out ordinary sessions.** Sixteen
   connections held at once did not delay ordinary sessions from the
   same peer (B3). On QUIC, the receiver releases its handshake permit as
   soon as the handshake completes (`transport/quic.rs`). On TCP, each
   held connection cost one descriptor for at most 5 s. M1 did not try
   more than 16.
4. **So M2 needs no receiver change.** Under S68-D1a and D4a, a losing
   leg is closed as soon as it finishes its transport phase. That is case
   B1, not B2. The worst case, a loser the initiator somehow fails to
   close, is still bounded at 5 s by the receiver.

## Not measured

- A real WAN, which stays blocked (Stage39-D5).
- More than 16 concurrent pre-open connections from one peer. Under
  S68-D4a there is at most one losing leg per local connection, and at
  most one background dial per provider.
- An IPv6 path.

## Next

**M2:** implement S68-D1a–D7a on the initiator only, with the unit tests
listed in S68-D8.
