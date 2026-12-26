# Stage72 M1 — IPv6 family for the Stage32 harness

**M1: PASS.** The harness can now run the Stage32 cells over IPv6, and
its IPv4 path is unchanged. This milestone changes test tooling only:
no daemon code, protocol, verdict or rule changes.

This is the M1 of the [Stage72 survey](STAGE72_IPV6_IMPAIRED_SURVEY.md)
(decisions S72-D0a–D6, all accepted 2026-12-26).

## What changed (tooling, commit `f902c47`)

- **`tests/integration/chaos.py`**:
  - `--family 4|6` (default 4) is carried into each sandbox through
    `WWP_CHAOS_FAMILY`.
  - Family 6 builds the same router topology with one ULA `/64` per
    link (`fd32:0:0:N::2`, router `::1`), `nodad`, an IPv6 default
    route and IPv6 forwarding in `r`. No IPv4 address is put on any
    link.
  - Every address between nodes (listeners, Pack addresses,
    advertisements, routed targets, Y's socket check) goes through
    `host()` and `address()`, which bracket IPv6.
  - The UDP-only classifier matches `protocol ipv6`, `ip6 protocol 17`
    on family 6.
  - `calibrate` and `time` refuse family 6, which is outside S72-D2a.
  - `host.json` and `summary.json` record the family.
- **`stage67_fallback.py` (S8) and `stage68_race.py` (S9)** take
  `--family` (6 only with `--s8` or `--s9`). S9's receiver address uses
  `address()`.
- **New:**
  - `stage72_family_diff.py`: the IPv4 identity check below;
  - `stage72_udp_smoke.py`: checks that the UDP-only impairment acts on
    IPv6;
  - `stage72_mtu.py`: the S72-D3a cells M-1280 and M-BH. A's link is
    at 1280 bytes on both ends, and A's route advertises an MSS of 1440
    so B learns the limit only from the path. The router counts the
    Packet Too Big (PTB) messages it sends (M-1280) or drops (M-BH).

## Checks

| Check | Result |
|---|---|
| IPv4 identity (`stage72_family_diff.py --base main`): every command of `build_network`, `impair` (every profile × node × `udp_only`), `start` and `pack_add`, old against new | **identical**, 513 of 513; `address()` equals the old f-string for every node and port |
| UDP-only impairment (`stage72_udp_smoke.py`, 100% UDP loss on A's link, no daemons) | IPv4 control and IPv6 both: 0 of 200 datagrams reached B, netem dropped 200, 20 of 20 TCP connections succeeded |
| Stage32 selection cells on IPv4: `S1:P0,S1:P2,S2:P0,S2:P2,S3:P0,S4:P0,S4:P2,S7:P0,S7:P2` | **PASS 9 of 9, 27 of 27 runs**; every certified verdict held. `target/stage32-chaos/results/20261226T193227Z-network` |
| IPv6 smoke: `--family 6 --cells S1:P0,S2:P0,S7:P2` | **PASS 3 of 3, 9 of 9 runs** (S1 1.16–1.20 s, S2 0.51–0.53 s, S7 10 of 10 QUIC selections each). `…/20261226T195500Z-network` |
| Python unit tests | 68 of 68 |

- Build: `werewolfd` `fbc7d174…1673`, the Stage69 binary, built from
  `f902c47` with a clean tree. No code has reached `main` since Stage69.
- Two more runs checked that the tools work. They are not M2 data and
  will not be used:
  - `stage72_mtu.py --cells M-1280` (`target/stage72/results/20261226T200035Z-mtu`):
    every transfer completed with matching hashes, and the router sent
    PTB in every QUIC run and in the first TCP run (B then cached the
    path MTU).
  - S8 with `--family 6` (`…/20261226T200413Z-stage67`): blackhole first
    session 0.26 s, so the UDP-only black hole acted on IPv6.
- Logs: `target/stage72/logs/m1-*.log`. All evidence stays outside Git.

## Next (M2)

These are the S72-D2a runs on this build, all with family 6:

- the Stage32 network matrix, S3-P2 left out;
- S8 and S9;
- the 13 Stage44 scenarios, 3 rounds;
- M-1280 and M-BH, 3 runs each.

The record will be `docs/STAGE72_IPV6_IMPAIRED.md`. Each cell is compared
with its certified IPv4 verdict (S72-D4a).
