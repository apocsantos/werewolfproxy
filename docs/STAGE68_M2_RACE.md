# Stage68 M2 — Racing the transport phases

**Status (2026-12-25): M2 PASS. For owner review.** This implements the
approved decisions S68-D1a to D7a
([survey](STAGE68_TRANSPORT_RACE_SURVEY.md)) on the initiator only, as
[M1](STAGE68_M1_MEASUREMENT.md) found no receiver change was needed. There
is no change to the wire protocol, handshake transcripts, OPEN, ACK,
receivers or target authorization.

## What changed

**Setup split (no behaviour change).** Each transport's setup is split at
the boundary it already had:
- **QUIC:** `QuicPeer::dial`, then the new `quic_fang::open_v3_on`.
  `connect_v3_on` is now those two calls.
- **Encrypted TCP:** connect and pinned TLS, then challenge, OPEN and
  ACK. `connect_tcp_session` keeps its single retry, and the new
  `connect_tcp_transport` / `open_tcp_session` pair keeps exactly that
  one retry.

**The race (S68-D1a, D2a, D3a; `transport/race.rs`).** For a direct
provider with a transport list, a connection that would try the
preferred transport (the Stage67 plan is `Preferred` or `Probe`) races
the two transport phases:
- The preferred leg starts first.
- The alternative starts 250 ms later if the preferred leg has not
  finished, or at once if the preferred leg fails first with no
  connection made.
- The first to finish wins.
- The losing leg is cancelled before it sends anything naming a target.
- OPEN and ACK run on the winner only, inside the unchanged Stage27
  selection. The receiver therefore contacts the target once, and
  nothing is read from the local socket before the ACK.

During a Stage67 skip window there is no race: the connection goes
straight to the alternative, as before.

**A lost preferred dial (S68-D4a).** If the alternative wins while the
preferred dial is still running, the dial goes on in the background:
- It sends nothing naming a target.
- It is limited to one per provider and bounded at 10 s; the dial's own
  5 s deadline normally ends it first.
- Whatever it yields is closed at once.
- Its result still feeds the Stage67 skip window. A `dial` failure opens
  the window. A connection, which means the peer answered, closes it.
- If the provider's slot is already taken, the leg is cancelled and
  counts as abandoned.

**Refusals (S68-D5a).** A `handshake`-class failure on either leg cancels
the other and moves the connection to the next provider, with no window
and no switch. A refusal of the session phase on the winner is handled
as in Stage67.

**Visibility (S68-D7a).** `fang list`'s `transport_selection` adds:
- `races`: connections where the alternative leg started;
- `race_wins`: per transport.

No new logs. The Stage67 switch and return logs are unchanged.

**Scope (S68-D6a).** Unchanged: single-transport Fangs, plain TCP,
routed hops, the Stage46 address race inside each leg, the Stage27 15 s
selection window (it bounds the whole race), and peer quotas (both legs
run in the provider's one slot).

## Validation

| Check | Result |
|---|---|
| `cargo fmt --all --check`; Clippy `-D warnings` | PASS |
| `cargo test --workspace --locked --offline` | **PASS: 537** (530 before, plus 7 new: 6 race tests and 1 for the counters and background slot) |
| `scripts/ci-local.sh` (full) | **PASS: 15 of 15** (`target/ci-local/20261225T110729Z`, clean tree; `routed_fang` 191 s, against 190 s in Stage67 M2). The first run failed only its source-preservation check, because this record's draft was written into `docs/` during the run; every functional test in it passed |
| Sandbox `stage68_race.py --m2` (below) | PASS |

The race tests check:
- a fast preferred leg never starts the alternative;
- the alternative starts after the head start, and the first leg to
  finish wins;
- a lost preferred leg is handed back still running;
- a preferred leg that wins cancels the started alternative;
- an early dial failure starts the alternative at once;
- a refusal on either leg cancels the other;
- a failed alternative leaves the preferred leg to finish.

**Sandbox run** (`target/stage32-chaos/results/20261225T110549Z-stage68/m2.json`,
commit `726d240`, `werewolfd`
`fbc7d174911633e3af3ddcd3dc3fcbd2dad55023f12df39a5e14dfd420881673`;
the tree was clean apart from the untracked draft of this record). A
`quic,tcp` Fang from A to B, with 1 KiB echo sessions.

| Phase | Sessions | Path | Time | `fang list` after |
|---|---|---|---|---|
| Baseline | 5 of 5 | QUIC, no race | 0.012–0.015 s | `using quic`, races 0 |
| UDP blackholed (netem `loss 100%`, UDP only), one session a second | **10 of 10** | TCP | first four **0.258–0.260 s** (TCP won the race), then 0.004–0.007 s once the background QUIC dial failed at 5 s and opened the window | `using tcp`, `retry_preferred_in_s 23`, races 4, TCP wins 4 |
| Healed, a session every 2 s | 13 of 13 | TCP, then **QUIC at 24.7 s** (window end) | — | `using quic` |
| UDP delayed 400 ms each way | 6 of 6 | TCP (won every race) | 0.258–0.260 s | **`using quic`** (no window: the background dials succeeded), races 10, TCP wins 10 |
| Delay removed | 5 of 5 | QUIC, no race | 0.012–0.015 s | unchanged |
| Target refused on B | 0 of 3 (refused) | — | 0.011–0.012 s | `using quic`, no race, no window; `sessions_failed` +3, class `handshake` |
| Target allowed again | 2 of 2 | QUIC | 0.013 s | `using quic` |

Compared with Stage68 M1 on unchanged code, the first blackholed
session took 5.008 s; here it took 0.258 s. After the 35 s settle, A and B
were alive at 16 fds and 5 threads each, within the Stage32 leak
margins.

## Behaviour to note

**A slow but working preferred path loses every race.** Under 3a, if the
preferred transport's setup takes longer than about 250 ms plus the
alternative's setup time, the alternative wins every connection. Each of
those connections pays the 250 ms head start. No window opens, because
the background dial succeeds. The sandbox shows this with 400 ms of UDP
delay: every session went over TCP in 0.26 s, while `fang list` still
showed `using quic`. This is the behaviour the survey chose (3a over 3b).
M3's new cell S9 covers it.

## Not changed

The protocol, receivers, single-transport Fangs, plain TCP, routed hops,
the Stage27 bounds and quotas, and the frozen releases.

## Next

**M3 regression:**
- the Stage12 proofs and the Stage18 harness;
- the Stage32 selection cells;
- S8, with the new bound that the first session after the blackhole
  takes under 1 s;
- the new cell S9, with UDP delayed.
