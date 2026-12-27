# Stage72 closure — IPv6 under the Stage32 impairments

**Status (2026-12-27): Stage72 CLOSED.** Over IPv6, `main` matches every
certified IPv4 verdict in the Stage32 network matrix, and S8 and S9 pass.
The 13 Stage44 scenarios behave the same in three rounds. The owner
accepted both M2 notes in writing as matches under the existing limits.
This is evidence a later rc.4 audit can cite. It is not an rc.4 audit,
and there is no version change, archive, tag or release. S3-P2 was not
run and stays EXCLUDED until the Quinn check on 2027-01-24.

## Milestones

| Milestone | PR | Result |
|---|---|---|
| Survey | #226 (`c650985`) | [decisions](STAGE72_IPV6_IMPAIRED_SURVEY.md) S72-D0a–D6 accepted 2026-12-26 |
| M1 harness | #227 (`773aadc`) | [record](STAGE72_M1_HARNESS.md): `chaos.py --family 6`; the IPv4 commands are identical (513 of 513); the IPv4 selection cells pass 9 of 9; the IPv6 smoke passes 3 of 3; the UDP-only classifier was shown to act on IPv6 |
| M2 sweep | #228 (`069a95d`) | [record](STAGE72_IPV6_IMPAIRED.md): all 46 network cells match; S8 and S9 pass 3 of 3; Stage44 13 scenarios × 3 rounds; the path-MTU cells |
| M3 closure | this record | `STATUS`, `INDEX`, `CHANGELOG` and `KNOWN_LIMITATIONS` |

## Owner decisions on the M2 notes

| Note | Cell | Decision |
|---|---|---|
| 1 | S2-P3: QUIC crawled to the 120 s bound in two runs, instead of going silent | accepted 2026-12-27 as a match under the P3 decision of 2026-10-28 ("end early or crawl") |
| 2 | S4-P3: 4 of 150 encrypted-TCP sessions over the 20 s open bound | accepted 2026-12-27 as a match under the S4 limit accepted in Stage69 |

No verdict, rule or harness changed, and no fix was made. S4-P3 stays
certified PASS.

## What is now true

- The Stage32 impairments run over IPv6 as well as IPv4, through
  `chaos.py --family 6`. The IPv4 default path is unchanged.
- On `werewolfd` `fbc7d174…1673`, at commit `773aadc`, every network
  cell and S8/S9 give the same verdict over IPv6 as over IPv4. The
  timings are within Stage69's spread.
- **Path MTU (informational, sandbox):**
  - Over a 1,280-byte IPv6 link that sends Packet Too Big, both
    transports complete.
  - Where Packet Too Big is dropped, a path-MTU black hole, encrypted
    TCP does not complete. It is reset by the 60 s liveness policy (F2),
    and does not hang. QUIC completes. This is recorded in
    `KNOWN_LIMITATIONS`.

## Correction to Stage69

The M2 run found that the Stage69 M1 record misdescribed finding 3
(S3-P3). The raw Stage69 cell shows that the TCP hop was reset in all
three runs, and the QUIC hop in run 1. The cell is a harness PASS
because every session ended within the bound, not because the transfers
completed. The [Stage69 record](STAGE69_MAIN_READINESS.md) now carries a
dated correction. The verdict and the P3 reading do not change.

## What remains

- S3-P2 (Quinn #2976) and the time campaign were not run over IPv6.
- A real IPv6 network was not tested: router advertisements, SLAAC,
  real path MTUs and a WAN.
- Link-local peers, which the Target Policy refuses, and NAT64/DNS64
  were not tested.
- Whether to mitigate the path-MTU black hole for TCP, for example with
  a lower MSS or `tcp_mtu_probing`, would be a separate owner-reviewed
  stage. No change is proposed.
- An rc.4 audit (Stage64 form) is a separate owner decision.
