# Stage68 survey — Racing the two transports of a transport list

**Decisions accepted (2026-12-25):** the owner merged this survey (PR
#216) and approved every recommendation: **0a, 1a, 2a, 3a, 4a, 5a, 6a,
7a** and the D8 milestones. [M1](STAGE68_M1_MEASUREMENT.md) measured the
cost and the receiver effect. The text below is the proposal as reviewed.

This survey follows the [Stage67 closure](STAGE67_CLOSURE.md) and works only on
Fangs that use a `quic,tcp` or `tcp,quic` transport list, which exist
only on `main`.

## Problem

With a transport list, Stage67 tries the two transports one after the
other. When the preferred transport cannot be reached, the alternative
starts only after the preferred dial fails. For QUIC that means waiting
for the full dial deadline (`hs::READ_WINDOW`, 5 s; `quic_fang::dial`).
In the [M3](STAGE67_M3_REGRESSION.md) S8 cell this shows up as:

- the **first connection** after UDP is blocked waits **5.01 s**, then
  succeeds over TCP;
- each **probe** at the end of a skip window waits another 5 s while UDP
  is still blocked. Over a 30-minute outage, with windows doubling
  30 s → 5 min, that is about 8 probes, each costing one client 5 s;
- connections during a window pay nothing extra (0.004–0.008 s).

A 5 s stall is long enough that an interactive client (SSH, HTTP) may
give up or retry before the fallback completes. A Happy Eyeballs-style
race (RFC 8305: start the second attempt after a short delay and use
whichever connects first) removes the stall without waiting on the
deadline.

## What the code allows

Each transport's setup already splits cleanly into two phases:

| Phase | QUIC (`quic_fang::connect_v3_on`) | Encrypted TCP (`tcp_encrypted::tcp_session_attempt`) |
|---|---|---|
| **Transport**: reach the peer, TLS 1.3 with the exact-SPKI pin | `peer.dial()` (the Stage46 address race inside it) and `handshake_confirmed` | `open_tcp` and the TLS `connector.connect` |
| **Session**: OPEN naming the target, verified ACK | `open_bi`, `QuicOpen`, `QuicAck` | challenge, `TcpOpen`, `TcpAck` |

The receiver contacts the target only after it reads a valid OPEN
(Stage39: the target connection is made before the ACK). A connection
the initiator closes after the transport phase, before it sends OPEN,
never reaches a target:

- the QUIC receiver closes it when the initiator closes, or at the
  first-stream deadline (`transport/quic.rs`);
- the TCP receiver sees EOF while waiting to receive its challenge.

So the race can stop **after the transport phase and before OPEN**.
The losing connection is closed with nothing sent on it, and only the
winner carries an OPEN. That keeps the rules Stage27 and Stage67 depend
on: one OPEN per local connection, nothing read from the local socket
before the ACK, and nothing replayed.

## Decisions

**S68-D0 — Do Stage68.**
- **0a (recommended):** yes, as M1–M4 below.
- 0b: no; the 5 s first-connection cost stays in `KNOWN_LIMITATIONS`.

**S68-D1 — What the race covers.**
- **1a (recommended):** the transport phase only. OPEN is sent on the
  winner alone, and the loser is closed before any OPEN.
- 1b: race the whole attempt, up to the ACK. Rejected: both legs would
  send OPEN, and the target would see two connections for one client,
  one of them dropped.
- 1c: no race; shorten the QUIC dial deadline for list Fangs (for
  example to 1 s). Simpler, but a slow or lossy UDP path would then fail
  over to TCP when it would have worked, and the cost is still paid on
  every probe.

**S68-D2 — Head start for the preferred transport.**
- **2a (recommended):** a fixed 250 ms (the RFC 8305 default). The
  alternative leg starts only if the preferred leg has not finished its
  transport phase by then, so a healthy preferred path sends no extra
  traffic.
- 2b: configurable per Fang. Needs a CLI and control field, and makes
  the profile format larger.
- 2c: adaptive, from measured RTT. Needs RTT state that does not exist
  today.

**S68-D3 — Which leg wins.**
- **3a (recommended):** the first leg to finish its transport phase
  wins, whichever it is. Because of the head start, the preferred leg
  wins whenever it is up and its transport phase takes under about
  250 ms plus the alternative's setup time.
- 3b: if the alternative finishes first, give the preferred leg an extra
  grace period before committing. Adds latency for no gain in security.

**S68-D4 — What the losing preferred leg tells the skip window.**
- **4a (recommended):** if the alternative wins while the preferred leg
  is still dialling, the preferred leg keeps dialling in the background
  until its own deadline. It sends no OPEN, and it is closed as soon as
  it finishes, whatever the result. Its result feeds the Stage67 skip
  window as now: a `dial` failure opens the window, so later
  connections skip the race entirely. A connection that succeeds closes
  the window. That background dial is bounded by the 5 s deadline, and
  is limited to one per provider at a time.
- 4b: cancel the losing leg and record nothing. No window would ever
  open, because the preferred leg would always lose before failing.
  Every connection in an outage would pay the 250 ms head start and
  send a QUIC Initial.
- 4c: cancel the losing leg and treat a lost race as a `dial` failure.
  This could open a window on a path that is only slower than TCP.

**S68-D5 — A refusal during the race.**
- **5a (recommended):** keep the Stage67 rule. If either leg fails with
  the `handshake` class (reached, then refused, for example an SPKI pin
  mismatch), the other leg is cancelled and the connection moves to the
  next provider. The same peer key is behind both transports, so the
  other leg would be refused the same way. A `handshake` failure of the
  winner after OPEN behaves as today.
- 5b: let the other leg continue. Rejected: it would mean retrying a
  peer that has already refused, over a different transport.

**S68-D6 — Scope.**
- **6a (recommended):** list Fangs and list providers in a service only
  (direct peers, as in S67-D6a). Unchanged:
  - single-transport Fangs and plain TCP;
  - routed hops;
  - the Stage46 address race inside each leg;
  - the Stage27 15 s selection window, which covers the whole race;
  - peer quotas: both legs run inside the provider's one slot, as the
    Stage67 alternative does.
- 6b: also race the transports of single-transport Fangs. Rejected:
  that would change what an operator asked for.

**S68-D7 — Visibility.**
- **7a (recommended):** `fang list`'s `transport_selection` gains a
  `races` count (connections where the alternative leg started) and
  `race_wins` per transport. Logs are rate-limited exactly like
  Stage67's switch and return logs. No new control command.
- 7b: no visibility change.

**S68-D8 — Milestones**, on `main` only, each by its own PR as in Stage67:
- **M1 (measure):** on unchanged `main`, in the Stage67 sandbox:
  - record the first-connection and probe costs (expected 5.0 s);
  - measure what the receiver sees from a connection closed right after
    TLS, both QUIC and TCP: logs, Stage45 `FangHealth` counts, fds and
    quota slots, and when each is released.

  This decides whether receivers need any change. A receiver change is
  out of scope without a separate owner review.
- **M2 (implement):** D1–D7, with unit tests on the race state:
  - the head start;
  - the first to finish wins;
  - the loser is closed with no OPEN sent;
  - the background dial is bounded and its result reaches the skip
    window;
  - a `handshake` failure cancels the other leg.
- **M3 (regression):**
  - Stage12 proofs and the Stage18 harness;
  - the Stage32 selection cells;
  - S8, rerun with a new pass bound: the first connection after the
    blackhole finishes in under 1 s;
  - a new cell S9, with UDP delayed rather than blocked (for example
    netem `delay 400ms`, UDP only). It checks that the race picks TCP
    without opening a skip window, and returns to QUIC when the delay is
    removed.
- **M4 (closure):** `KNOWN_LIMITATIONS`, `STATUS`,
  `TRANSPORT_ARCHITECTURE`, `INDEX`, `CHANGELOG`.

## Risks

- **Extra traffic.** During an outage, each probe sends traffic on both
  transports. Under 4a this happens only at window ends, as now. On a
  healthy path, under 2a, no second leg starts.
- **Receiver noise.** Each lost race leaves the receiver an
  authenticated TLS connection that closes with no OPEN. M1 measures
  whether this counts as a failure, holds a quota slot, or is logged.
  If it is costly, the fallback is 1c or 0b. It is not a receiver
  change made without review.
- **Visible behaviour.** An observer on the path can see that a client
  tried both transports. This is no worse than Stage67's sequential
  fallback, which already uses both.
- **No change** to the wire format, handshake transcripts, OPEN and ACK,
  crypto, trust, or the frozen releases.
