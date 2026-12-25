# Stage68 M3 — Regression

**Status (2026-12-25): M3 PASS. Test harness and docs only.** This is the
regression for [M2](STAGE68_M2_RACE.md) (merged in PR #218, `250e7d8`), as
set out in S68-D8 of the [survey](STAGE68_TRANSPORT_RACE_SURVEY.md). No
daemon code changed in M3.

**Build:** `main` at `250e7d8` plus the harness commit `b90130d`, with a
clean tree. The certification and release `werewolfd` are the same:
`fbc7d174911633e3af3ddcd3dc3fcbd2dad55023f12df39a5e14dfd420881673`.
Logs: `target/stage68/m3/`.

## Gates

| Gate | Command | Result |
|---|---|---|
| Stage12 TLS matrix | `cargo run [--release] --locked --offline` in `tests/stage12_tls_auth` | PASS: 9 of 9, debug and release |
| Stage12 Quinn proof | the same, in `tests/stage12_quinn_auth` | COMPLETE: 16 of 16, debug and release |
| Stage18 CLI harness | `tests/stage18_cli/provisioning.py` on the release binaries (`werewolfctl` `79a63263…`), short `--tmp-parent` | PASS: 7 of 7 |
| Rust tests, ci-local | (M2, same daemon code) | 537 tests; 15 of 15 |
| **S8, updated** | `tests/integration/stage67_fallback.py --s8` | **PASS: 3 of 3 runs** |
| **New cell S9** | `tests/integration/stage68_race.py --s9` | **PASS: 3 of 3 runs** |
| Stage32 cells touching Fang selection | `chaos.py network --cells S1:P0,S1:P2,S2:P0,S2:P2,S3:P0,S4:P0,S4:P2,S7:P0,S7:P2` | **PASS: 9 of 9 cells, 27 of 27 runs**, every certified verdict held |

## S8: UDP blackhole, fallback and return

`target/stage32-chaos/results/20261225T115313Z-stage67/s8.json`. Before
Stage68, the first blackholed session had to take one QUIC dial deadline
(4–7 s). It must now take **under 1 s**, and the cell gains one rule:
after the lost QUIC dial has failed, a session inside the window must
skip QUIC.

| Rule | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| Baseline: 3 sessions intact over QUIC | yes | yes | yes |
| UDP blackholed: 8 sessions intact over TCP, each under 1 s | first 0.256 s, max 0.26 s | first 0.259 s, max 0.26 s | first 0.259 s, max 0.26 s |
| 6 s in: the window is open and a session skips QUIC (under 0.2 s) | yes | yes | yes |
| Healed: every session intact, QUIC again by the window's end + 10 s | 30.9 s (28 s left at heal) | 30.9 s | 30.9 s |
| Target refused on B: sessions fail as `handshake`, with no switch and no window | yes | yes | yes |
| Re-allowed: a session intact over QUIC | yes | yes | yes |
| `quic,tcp-plain`, `tcp-plain,quic` and `bogus` refused | yes | yes | yes |
| After settle: both daemons alive within the Stage32 leak margins | yes | yes | yes |

For comparison, Stage67 M3 measured 5.01 s for the first session on the
same cell.

## S9: UDP delayed, slow but working QUIC

`target/stage32-chaos/results/20261225T115657Z-stage68/s9.json`. Each
run uses a fresh `quic,tcp` Fang, with netem `delay 400ms` on UDP only,
at both ends of A's link.

| Rule | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| Baseline: 3 sessions intact over QUIC | yes | yes | yes |
| Delayed: 6 sessions intact over TCP, each 0.2–1 s (TCP won the race) | 0.258–0.261 s | 0.259–0.260 s | 0.259–0.261 s |
| No window opens (`using quic`), because the background QUIC dials succeeded | yes | yes | yes |
| TCP race wins grew by exactly 6 | yes | yes | yes |
| Delay removed: 3 sessions over QUIC, each under 0.2 s, with no race | 0.012–0.014 s | 0.010–0.012 s | 0.012–0.015 s |
| After settle: both daemons alive within the Stage32 leak margins | yes | yes | yes |

This confirms the behaviour noted in M2, which follows from S68-D3a. A
working QUIC path whose setup takes longer than about 250 ms loses every
race, and each connection pays the 250 ms head start. It never fails,
and it never opens a window.

## Stage32 cells

Results: `target/stage32-chaos/results/20261225T120017Z-network`. Every
cell's historical verdict is PASS, and every cell passed again:

| Cell | Runs |
|---|---|
| S1-P0 (encrypted TCP) | 1.08–1.11 s |
| S1-P2 | 64.3–86.0 s |
| S2-P0 (QUIC) | 0.50–0.53 s |
| S2-P2 | 6.8–12.0 s |
| S3-P0 (routed, both hops) | QUIC hop 0.77–0.84 s, TCP hop 1.13–1.21 s |
| S4-P0 (50 sessions per transport) | 50/50 each; QUIC max 0.015 s, TCP max 0.009 s |
| S4-P2 | 50/50 each; QUIC max 2.0 s, TCP max 5.9 s |
| S7-P0, S7-P2 (secure selector) | QUIC 10 of 10 every run |

S1-P2's upper run (86.0 s) is above Stage67 M3's range (57.8–68.2 s) but
well inside its cell bound, and the cell PASSES. That cell uses a
single-transport encrypted-TCP Fang, which Stage68 does not touch. The
spread is in line with the cell's history of P2 burst loss.

## Not run

- The Stage32 cells M2 does not touch: S5 control plane, S6 fences,
  S3-P2 (excluded) and the time campaign.
- A real-WAN check (the VPS is off-limits).
- An IPv6 path.

## Next

**M4 closure:** `KNOWN_LIMITATIONS`, `STATUS`, `TRANSPORT_ARCHITECTURE`,
`INDEX` and `CHANGELOG`.
