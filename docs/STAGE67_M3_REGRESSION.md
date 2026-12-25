# Stage67 M3 — Regression

**Status (2026-12-25): M3 PASS. Test harness and docs only.** This is the
regression for [M2](STAGE67_M2_FALLBACK.md) (merged in PR #213,
`67c5b8d`), as set out in S67-D7a of the
[survey](STAGE67_TRANSPORT_FALLBACK_SURVEY.md). No daemon code changed in M3.

**Build:** `main` at `67c5b8d` plus the S8 harness commit `9943e66`, with a
clean tree. The certification and release `werewolfd` are the same:
`c56b85f7c1d65a2d49b413c2a0240ddc23f605489f40ecd93d3178ba94b1791f`.

## Gates

| Gate | Command | Result |
|---|---|---|
| Stage12 TLS matrix | `cargo run [--release] --locked --offline` in `tests/stage12_tls_auth` | PASS: 9 of 9, debug and release |
| Stage12 Quinn proof | the same, in `tests/stage12_quinn_auth` | COMPLETE: 16 of 16, debug and release |
| Stage18 CLI harness | `tests/stage18_cli/provisioning.py` on the release binaries, short `--tmp-parent` | PASS: 7 of 7 |
| Rust tests, ci-local | (M2, same daemon code) | 530 tests; 15 of 15 |
| **New cell S8** | `tests/integration/stage67_fallback.py --s8` | **PASS: 3 of 3 runs** |
| Stage32 cells touching Fang selection | `chaos.py network --cells S1:P0,S1:P2,S2:P0,S2:P2,S3:P0,S4:P0,S4:P2,S7:P0,S7:P2` | **PASS: 9 of 9 cells, 27 of 27 runs**, every certified verdict held |

## S8: `quic,tcp` fallback and return

`target/stage32-chaos/results/20261225T003427Z-stage67/s8.json`. Each run
uses a fresh `quic,tcp` Fang from A to B in a Stage32 sandbox, and a run
PASSES only if every rule below holds (the harness docstring defines
them).

| Rule | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| Baseline: 3 sessions intact over QUIC | yes | yes | yes |
| UDP blackholed: 8 sessions intact over encrypted TCP | yes | yes | yes |
| First blackholed session pays one QUIC dial deadline (4–7 s) | 5.01 s | 5.01 s | 5.01 s |
| The rest skip QUIC (< 2 s) | max 0.008 s | max 0.008 s | max 0.007 s |
| Healed: every session intact; QUIC again by the window's end + 10 s | 30.9 s (29 s left at heal) | 30.9 s | 30.9 s |
| Target refused on B: sessions fail, counted as `handshake`, no switch and no window | yes | yes | yes |
| Re-allowed: a session intact over QUIC | yes | yes | yes |
| `quic,tcp-plain`, `tcp-plain,quic` and `bogus` refused with `FANG_BAD_TRANSPORT` | yes | yes | yes |
| After settle: both daemons alive within the Stage32 leak margins | yes (16/16 fds) | yes | yes |

Every completed session's echo matched (SHA-256), so no application byte
was replayed or lost across a fallback.

S8 lives in the Stage67 harness, not in `chaos.py`. That keeps the
certified Stage32 harness unchanged, while reusing its sandbox, netem,
client, echo and leak code.

## Stage32 cells

Results: `target/stage32-chaos/results/20261225T003931Z-network`. Every
cell's historical verdict is PASS, and every cell passed again:

| Cell | Runs |
|---|---|
| S1-P0 (encrypted TCP) | 1.14–1.21 s |
| S1-P2 | 57.8–68.2 s |
| S2-P0 (QUIC) | 0.52–0.56 s |
| S2-P2 | 7.0–12.8 s |
| S3-P0 (routed, both hops) | QUIC hop 0.78–0.84 s, TCP hop 1.21–1.24 s |
| S4-P0 (50 sessions per transport) | 50/50 each, max 0.014 s |
| S4-P2 | 50/50 each, max 4.2 s |
| S7-P0, S7-P2 (secure selector) | QUIC 10 of 10 every run |

## Not run

Stage32 cells other than those listed above, which M2 does not touch:
S5 control plane, S6 fences, S3-P2 (excluded) and the time campaign.
There was no real-WAN check (the VPS is off-limits).

## Next

M4 closure: KNOWN_LIMITATIONS, STATUS (the "automatic return" known gap)
and TRANSPORT_ARCHITECTURE ("not yet implemented") updated; Stage67 closed.
