# Stage73 closure — TCP over IPv6 path-MTU black holes

**Status (2026-12-27): Stage73 CLOSED.** `main` clamps the TCP MSS to
1220 on its IPv6 peer-facing sockets. Over an IPv6 path that drops
ICMPv6 Packet Too Big, encrypted and plain TCP now complete, where they
carried no data before. IPv4 is unchanged. The owner accepted the one M2
finding, S3-P5, as a limit. The change is on `main` only, not in rc.3.
There is no version change, archive, tag or release; an rc.4 audit would
include it.

## Milestones

| Milestone | PR | Result |
|---|---|---|
| Survey | #230 (`4b0ab82`) | [decisions](STAGE73_TCP_PMTU_SURVEY.md) S73-D0a–D6 accepted 2026-12-27 |
| M1 clamp | #231 (`3aff574`) | [record](STAGE73_M1_CLAMP.md): `TCP_MAXSEG` 1220 on IPv6 dials and the encrypted-TCP session listener; 4 unit tests; the `stage72_mtu.py` plain-TCP leg and `--bins`. The owner kept a dual-stack `[::]` listener unclamped |
| M2 verification | #232 (`7c51939`) | [record](STAGE73_TCP_PMTU.md): every S73-D5 expectation met except S3-P5 |
| M3 closure | this record | `STATUS`, `INDEX`, `CHANGELOG`, `KNOWN_LIMITATIONS`, `OPERATIONS` |

## Owner decisions

| Item | Decision |
|---|---|
| Dual-stack `[::]` listener (M1) | kept unclamped, 2026-12-27, so IPv4 clients of that listener keep their full MSS |
| S3-P5 (M2): the routed TCP hop under 200 ± 100 ms jitter took 112.4 s, reached the 120 s bound once while still progressing (2,049,496 of 2,097,152 B), and took 112.0 s, against 78–96 s before; a harness FAIL, because F3 covers only QUIC hops | accepted 2026-12-27 as a limit of the clamp. S3-P5 stays certified EXCLUDED (F3). The F3 rule and the harness are unchanged, and the cause was not tested |

## What is now true

- **IPv6 TCP survives path-MTU black holes.** In the Stage72 M-BH cell,
  encrypted TCP and plain TCP complete 3 of 3 in about 1.2 s and 0.34 s,
  with no Packet Too Big needed. On the Stage69 binary they carried 0
  bytes (reset at about 61 s, and the 120 s bound). QUIC is unchanged.
- Live IPv6 sessions run at MSS 1208 (the 1220 clamp less TCP
  timestamps), against 1428 before. IPv4 stays at 1448.
- One clamped end is enough. A `main` receiver bound to a specific IPv6
  address, or to `[::]` with `IPV6_V6ONLY`, also covers rc.3 dialers. A
  receiver on dual-stack `[::]` covers only dialers that clamp
  themselves, that is `main`.
- Every other IPv6 cell (S1, S3, S4), the IPv4 selection cells, and S8
  and S9 on both families match their certified verdicts. ci-local 15/15
  and `cargo audit` are clean.
- IPv4 path-MTU black holes are not covered by the clamp. Operators can
  set `net.ipv4.tcp_mtu_probing=1` ([OPERATIONS](OPERATIONS.md#path-mtu)).

## What remains

- No real IPv6 network or WAN was tested. Paths that add extension
  headers below 1,280 bytes still need Packet Too Big.
- The S3-P5 slowdown's cause (segment count under jitter) was not
  confirmed by a diagnostic.
- A configurable MSS (S73-D3b) was not added.
- rc.4 stays held for the Quinn check on 2027-01-24; an rc.4 audit
  (Stage64 form) is a separate owner decision.
