# Stage67 M2 — Transport fallback and return

**Status (2026-12-25): M2 PASS. For owner review.** This implements the
approved decisions S67-D1a, D2a, D3a and D4a
([survey](STAGE67_TRANSPORT_FALLBACK_SURVEY.md)), plus the strict
transport parsing that [M1](STAGE67_M1_REPRODUCTION.md) found was missing.
There is no change to the wire protocol, handshake, OPEN, receiver or
target authorization.

## What changed

**Transport values (S67-D2a, M1 finding 4).** `policy::checked_transport`
accepts exactly `quic`, `tcp` and `tcp-plain`, or the lists `quic,tcp`
and `tcp,quic` (spaces around the comma are allowed). Everything else is
refused with `FANG_BAD_TRANSPORT`. This includes unknown values, case
variants, repeats and any list containing `tcp-plain`. The check sits at
the two places every open goes through (`open_fang_with_profile` and
`open_provider_fang`) and at `fang.profile.add`. Before this change, an
unknown value silently opened a QUIC Fang. `werewolfctl fang create` and
`service connect` accept the two lists.

**Per-connection fallback (S67-D1a).** A Fang with a list is a Stage27
selection Fang:
- A direct peer becomes the only provider.
- In a service with fallbacks, every direct provider gets the list.
- Each direct provider has its preferred path and the other transport
  as an `alternative`. The TCP path comes from the same `quic://`
  address, as `--transport tcp` already does.
- Each local connection tries the preferred path, then the alternative,
  then the next provider. The Stage27 boundary is unchanged: an attempt
  is abandoned only before its ACK verifies and before any byte is read
  from the local socket, so nothing is replayed.
- The 15 s selection window and the peer quotas are unchanged. The
  alternative runs inside the provider's existing quota slot, not as an
  extra provider.
- A routed peer keeps its route's hop. A list Fang to a routed peer is
  refused (S67-D6a), and in a service a routed provider gets no
  alternative.

**Skip window (S67-D3a).** `transport/fallback.rs` keeps one `Preference`
per provider:
- A `dial` failure of the preferred transport opens a window of 30 s,
  doubling on each repeat up to 5 min. Concurrent failures inside a
  window do not extend it.
- During the window, new connections go straight to the alternative.
- When the window ends, exactly one connection probes the preferred
  transport while the others keep skipping it. If the probe is
  cancelled, the slot is freed for the next connection.
- Any established preferred session closes the window and resets the
  doubling.
- A `handshake` failure, where the peer was reached and refused, neither
  opens a window nor moves to the alternative. The connection goes on to
  the next provider.

**Visibility (S67-D4a).** For list Fangs only, `fang list` adds
`transport_selection`, with one entry per provider: `order`, `state`
(`using`, plus `retry_preferred_in_s` during a window), sessions per
transport, and `last_switch` (`to`, `seconds_ago`). Each switch and each
return is logged once, at most once per window (at least 30 s apart). The
output for other Fangs is unchanged. The `transport` field shows the list
(`quic,tcp`); for a service it is appended to the provider list.

## Validation

| Check | Result |
|---|---|
| `cargo fmt --all --check`; Clippy `-D warnings` | PASS |
| `cargo test --workspace --locked --offline` | **PASS: 530** (522 before, plus 8 new: strict parsing, list resolution, and 6 skip-window tests covering doubling to the 5-min cap, the single probe, release of a cancelled probe, reset on success or a reached peer, no extension inside a window, and no window on `handshake`) |
| `scripts/ci-local.sh` (full) | **PASS: 15 of 15** (`target/ci-local/20261225T002045Z`; `routed_fang` 190 s, against 194 s in Stage66) |
| Sandbox `stage67_fallback.py --m2` (below) | PASS |

**Sandbox run** (`target/stage32-chaos/results/20261225T001819Z-stage67/m2.json`,
build `c65ed22`, clean tree, `werewolfd` `c56b85f7…791f`): a `quic,tcp`
Fang from A to B, with 1 KiB echo sessions.

| Phase | Sessions | Path | Time |
|---|---|---|---|
| Baseline | 10 of 10 | all QUIC | 0.010–0.013 s |
| UDP blackholed (netem `loss 100%`, UDP only) | **10 of 10** | all encrypted TCP | first **5.01 s** (the QUIC dial deadline, then TCP), the rest 0.004–0.005 s (skip window) |
| Healed, a session every 2 s | 18 of 18 | TCP until 28.8 s, **QUIC from 30.9 s** | 0.005–0.012 s |

`fang list` at each step:
- Baseline: `using quic`.
- During the blackhole: `using tcp, retry_preferred_in_s 29`, last switch
  to TCP.
- After the return: `using quic`, last switch to QUIC.

The probe that ended the window succeeded at once.

Refused with `FANG_BAD_TRANSPORT`: `quic,tcp-plain`, `tcp-plain,tcp`,
`bogus` and `quic,quic`. `tcp,quic` opened and is listed as `tcp,quic`.
After settle, A and B were alive at their baseline fds (18 and 16) and
within the Stage32 leak margins.

Compared with M1 on unchanged code: a single-transport QUIC Fang completed
0 of 10 sessions during the same blackhole, each failing at 5.0 s.

## Not changed

The protocol, receivers, single-transport Fangs, plain TCP, routed hops,
the Stage27 bounds and quotas, and the frozen releases.

## Next

**M3 regression:** the Stage12 proofs, the Stage18 harness, and the
Stage32 cells that touch Fang selection (S2, S1, S4, S7 and the S3-P0
routed path), which must keep their certified verdicts. Also a new
chaos cell S8: a `quic,tcp` Fang under a UDP blackhole, then healed,
checking that every session completes, the return happens within the
window, nothing goes over plain TCP and nothing is replayed after the
ACK. Then **M4**: closure, KNOWN_LIMITATIONS, STATUS and
TRANSPORT_ARCHITECTURE.
