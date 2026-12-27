# Stage69 closure — Full re-check of `main`

**Status (2026-12-26): Stage69 CLOSED. Reading: READY WITH FINDINGS.**
The owner accepted findings 1, 2 and 4 in writing as the documented
burst-loss (P3) limit. This reading is advice for a later rc.4 decision,
not an rc.4 audit. There is no version change, archive, tag or release.
S3-P2 still blocks any certification claim for the routed QUIC hop
(Quinn #2976).

## Milestones

| Milestone | PR | Result |
|---|---|---|
| Survey | #221 | decisions 0a–5a and the D6 milestones accepted 2026-12-25 |
| M1 sweep | #222 (`e4d2905`) | [record](STAGE69_MAIN_READINESS.md): 42 of 46 network cells and every other check match; four P3 findings, with no crash, hash mismatch, downgrade, fence failure or leak; NOT READY pending findings 1, 2 and 4 |
| Diagnosis | #223 (`013b5c9`) | [Stage70](STAGE70_P3_DIAGNOSIS.md): A/B test against the frozen rc.3 binary; finding 4 is the same on rc.3 |
| Diagnosis | #224 (`0e3e21f`) | [Stage71](STAGE71_S2_SEND_SIDE.md): the S2-P3 silent stall is on both builds (1 and 1 of 30); in all 45 long silences A kept sending and the loss was in the network |
| M2 closure | this record | `STATUS`, `INDEX`, `CHANGELOG` and `KNOWN_LIMITATIONS` updated |

## Owner decisions on the findings

| Finding | Cell | Decision | Basis |
|---|---|---|---|
| 1 | S1-P3: encrypted TCP crawled to the 120 s bound | accepted 2026-12-26 as the P3 limit ("end early or crawl") | M1 record |
| 2 | S2-P3: QUIC silent to the 120 s bound without a reset | accepted 2026-12-26 as the P3 limit | Stage70 and Stage71: the stall also occurs on rc.3; the daemon keeps sending; losses come from burst loss and probe backoff |
| 3 | S3-P3: PASS 3 of 3 | no decision needed (better than certified; corrected 2026-12-27: a harness PASS whose sessions ended early, within the P3 limit, see [Stage72 closure](STAGE72_CLOSURE.md)) | M1 record |
| 4 | S4-P3: one encrypted-TCP session outside the 20 s open bound | accepted 2026-12-26 as the P3 limit applied to S4 | Stage70: the same on rc.3 (19 against 21 of 1,500); TCP retransmission backoff |

No verdict, rule or harness changed. The cells keep their certified
verdicts. S4-P3 stays certified PASS; its accepted limit is recorded in
`KNOWN_LIMITATIONS`. No fix was made (S69-D4a).

## What is now true

- The checked `main` binary is `werewolfd` `fbc7d174…1673` and
  `werewolfctl` `79a63263…d2f2`, at commit `6025988`. Outside P3 it
  matches every certified verdict in the survey's table, for the cells
  and checks that were run.
- Under P3, `main` behaves as rc.3 does in these A/B tests. The
  comparisons were limited to S2 and S4, under the Stage38 reading rule,
  so they make no claim about rates.

## What remains

- S3-P2 was not run (S69-D2a). It remains EXCLUDED until the Quinn
  check on 2027-01-24.
- No test ran over a real WAN or over IPv6.
- An rc.4 audit (Stage64 form) is a separate owner decision.
