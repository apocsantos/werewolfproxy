# Stage68 closure — Transport race

**Status (2026-12-25): Stage68 CLOSED.** All four milestones of the
[survey](STAGE68_TRANSPORT_RACE_SURVEY.md) (decisions S68-D0a–D7a and the
D8 milestones, accepted 2026-12-25) are on `main`. Stage68 is development
work on `main` only; `v1.0.0-rc.3` and earlier stay frozen and do not
contain it.

## Milestones

| Milestone | PR | Result |
|---|---|---|
| M1 measurement | #217 (`3eaf3f6`) | [COMPLETE](STAGE68_M1_MEASUREMENT.md): with UDP blocked, the first connection and each probe cost 5.0 s; a receiver connection closed before OPEN is unlogged and released at once, and one held open is closed by the receiver at 5 s on both transports; no receiver change needed |
| M2 implementation | #218 (`250e7d8`) | [PASS](STAGE68_M2_RACE.md): transport phases raced with a 250 ms head start, OPEN on the winner only, losing preferred leg finished in the background (one per provider) and fed to the skip window, `races` and `race_wins` in `fang list`; 537 tests, ci-local 15/15 |
| M3 regression | #219 (`2c0a18a`) | [PASS](STAGE68_M3_REGRESSION.md): S8 3/3 with every blackholed session under 1 s (first 0.26 s, against 5.01 s in Stage67 M3); new cell S9 3/3; Stage32 selection cells 9/9 (27/27 runs); Stage12 TLS 9/9 and Quinn 16/16, debug and release; Stage18 7/7 |
| M4 closure | this record | `KNOWN_LIMITATIONS`, `STATUS`, `TRANSPORT_ARCHITECTURE`, `INDEX` and `CHANGELOG` updated |

## What is now true on `main`

- For a `quic,tcp` or `tcp,quic` Fang or direct service provider, a
  connection that would try the preferred transport races the transport
  phase of both (QUIC dial; TCP connect and pinned TLS). The alternative
  starts 250 ms after the preferred one, or at once if the preferred
  fails with no connection. The first to finish wins.
- OPEN, ACK and the session run on the winner alone, inside the
  unchanged Stage27 selection. The loser is closed before any OPEN, so
  the target sees one connection per client and no byte is replayed.
- A preferred leg that loses while still dialling finishes in the
  background (at most one per provider, bounded at 10 s), sends no OPEN,
  and its result feeds the Stage67 skip window. During an outage the
  window opens after the first few connections, and later ones skip the
  race.
- A `handshake` refusal on either leg cancels the other and moves to
  the next provider, as in Stage67.
- A healthy preferred path sends no second leg.

## What remains

- Not exercised over a real WAN (the VPS is off-limits; Stage39-D5 stays
  blocked). The evidence is sandbox namespaces with netem.
- A preferred path whose transport phase takes longer than about 250 ms
  plus the alternative's setup (S9: UDP delayed 400 ms) loses every race
  by design. Each connection then uses the alternative and pays the
  250 ms head start; no skip window opens, because the background dial
  succeeds.
- The head start is fixed (S68-D2a); no per-Fang setting, no RTT
  adaptation.
- Routed hops, single-transport Fangs and plain TCP are unchanged
  (S68-D6a).
- Cells not re-run in M3, because M2 does not touch them: S5, S6, S3-P2
  and the time campaign. IPv6 was not exercised.

No wire, handshake, OPEN, receiver, crypto or trust change was made.
