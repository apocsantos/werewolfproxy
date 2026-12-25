# Stage67 M1 — Transport fallback gap reproduction

**Status (2026-12-24): M1 CONFIRMED. Docs and test harness only.** No
daemon code changed. Decisions S67-D0–D7 were approved by the owner as
recommended ([survey](STAGE67_TRANSPORT_FALLBACK_SURVEY.md)).

## Setup

- `python3 -B tests/integration/stage67_fallback.py`: a Stage32 sandbox
  (`unshare -rmnp`, private root, namespaces A, B and a router). Nothing
  outside it is touched.
- Certification build from `main` + the harness commit `f674f36`
  (clean tree): `werewolfd`
  `1b182db5b51e420061ba6a8c5465f6bac3647e7a5d814604c2d3808da0f8c916`.
  This is identical to the Stage66 candidate build; the code is the same.
- A has a QUIC Fang (`127.0.0.1:17201`) and an encrypted TCP Fang
  (`127.0.0.1:17202`) to B's echo target. Each phase runs ten sequential
  1 KiB duplex echo sessions on each Fang.
- **UDP blackhole:** netem `loss 100%` on UDP only (the S7 prio/u32
  filter), on both ends of A's link.
- Results: `target/stage32-chaos/results/20261224T225721Z-stage67/m1.json`.

## Results

| Phase | QUIC Fang | Encrypted TCP Fang | QUIC Fang `fang list` |
|---|---|---|---|
| Baseline | 10 of 10, median 0.012 s | 10 of 10, median 0.007 s | 0 failed |
| UDP blackholed | **0 of 10**, every session reset at **5.0 s** | 10 of 10, median 0.005 s | 10 failed, last class **`dial`** |
| Healed | 10 of 10, median 0.011 s; the first session after healing succeeded | 10 of 10 | (counters are cumulative) |

After settle, both daemons were alive and within the Stage32 leak
margins (A: 19 fds, the same as the baseline).

## Findings

1. **The gap is confirmed.** With UDP blocked, every connection to a QUIC
   Fang fails after the 5 s handshake deadline, as a reset to the
   application. Encrypted TCP to the same peer, host and port works
   throughout. Nothing moves the application onto TCP.
2. **The failure is classified `dial`.** QUIC with no answer is counted
   under Stage45's `dial` class (no connection was made), not
   `handshake`. The S67-D3a skip window, which opens on `dial` failures
   only, therefore triggers in exactly this case.
3. **Recovery needs no daemon state today.** Once UDP heals, the next QUIC
   session succeeds. Under 3a, the return to QUIC is therefore bounded
   by the skip window (30 s to 5 min), not by any extra recovery work.
4. **Unknown transport values are silently treated as QUIC.**
   `fang.open` with `transport` set to `quic,tcp`, `tcp,quic` or `bogus`
   opens a QUIC Fang and returns `"transport": "quic"`. The
   `select_peer_transport` fallthrough `_ =>` accepts any string other
   than `tcp`/`tcp-plain`. This is not a downgrade (QUIC is
   authenticated), but `tcp,quic` silently ignores the operator's
   order. **M2 scope:** parse the transport value strictly. Accept
   exactly `quic`, `tcp` and `tcp-plain`, plus a list of `quic` and `tcp`
   in any order without repeats. Refuse everything else, including any
   list containing `tcp-plain` (S67-D2a), with a clear error. The same
   parsing applies to `fang.open`, service opens and Fang profiles.

## Next

M2 implements S67-D1a, D2a, D3a and D4a, plus the strict parsing above,
on the Stage27 selection loop (`transport/failover.rs`). This harness
gains the M3 phases: a `quic,tcp` Fang, every session completing over
TCP while UDP is blocked, return to QUIC within the window, and no
plain TCP use.
