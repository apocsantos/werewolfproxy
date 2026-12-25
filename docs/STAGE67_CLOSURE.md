# Stage67 closure — Transport fallback and return

**Status (2026-12-25): Stage67 CLOSED.** All four milestones of the
[survey](STAGE67_TRANSPORT_FALLBACK_SURVEY.md) (decisions S67-D0a–D7a,
accepted 2026-12-24) are on `main`. Stage67 is development work on
`main` only; `v1.0.0-rc.3` and earlier stay frozen and do not contain it.

## Milestones

| Milestone | PR | Result |
|---|---|---|
| M1 reproduction | #212 (`12c800e`) | [CONFIRMED](STAGE67_M1_REPRODUCTION.md): with UDP blackholed, a QUIC Fang failed 0 of 10 sessions at the 5 s dial deadline (`dial` class); unknown transport values silently opened QUIC |
| M2 implementation | #213 (`67c5b8d`) | [PASS](STAGE67_M2_FALLBACK.md): `quic,tcp` / `tcp,quic` lists, per-connection fallback inside the Stage27 selection, skip window (30 s doubling to 5 min, single probe), `transport_selection` in `fang list`, strict transport values; 530 tests, ci-local 15/15 |
| M3 regression | #214 (`20180e5`) | [PASS](STAGE67_M3_REGRESSION.md): new sandbox cell S8 3/3; Stage32 selection cells 9/9 (27/27 runs) at their certified verdicts; Stage12 TLS 9/9 and Quinn 16/16, debug and release; Stage18 7/7 |
| M4 closure | this record | `KNOWN_LIMITATIONS`, `STATUS`, `TRANSPORT_ARCHITECTURE`, `INDEX` and `CHANGELOG` updated |

## What is now true on `main`

- A Fang to a direct peer, or a service's direct providers, can use the
  transport list `quic,tcp` or `tcp,quic`. Each local connection tries
  the preferred transport, then the other, then the next provider. An
  attempt is abandoned only before its ACK verifies, so no byte is
  replayed.
- A `dial` failure of the preferred transport opens a skip window; when
  it ends, one probe connection returns to the preferred transport
  automatically. A `handshake` failure never switches transport.
- Plain TCP is never part of a list. Unknown or malformed transport
  values are refused with `FANG_BAD_TRANSPORT` instead of meaning QUIC.

## What remains

- Not exercised over a real WAN (the VPS is off-limits; Stage39-D5 stays
  blocked). The evidence is sandbox namespaces with netem.
- Routed peers keep their fixed hop (S67-D6a): no list on a routed Fang,
  no alternative for a routed provider.
- No shared transport trait (S67-D5a) and no health scoring beyond the
  per-provider state (S67-D4a).
- Cells not re-run in M3, because M2 does not touch them: S5, S6, S3-P2
  and the time campaign.

No wire, handshake, OPEN, receiver, crypto or trust change was made.
