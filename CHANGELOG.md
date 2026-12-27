# Changelog

## Unreleased

- Tokio 1.53.4 (LTS), which fixes RUSTSEC-2026-0386; the audit exception is removed ([Stage66 trial](docs/STAGE66_TOKIO_TRIAL.md)). Not in any tagged candidate.
- Fang transport lists `quic,tcp` and `tcp,quic` with per-connection fallback, a skip window and automatic return to the preferred transport; unknown transport values are now refused ([Stage67 closure](docs/STAGE67_CLOSURE.md)). Not in any tagged candidate.
- Transport lists race the two transports before OPEN with a 250 ms head start, so a blocked preferred transport costs about 0.26 s instead of 5 s on the first connection and each probe; `fang list` shows `races` and `race_wins` ([Stage68 closure](docs/STAGE68_CLOSURE.md)). Not in any tagged candidate.
- The full re-check of `main` reads READY WITH FINDINGS. Three P3 burst-loss findings were accepted as the documented limit; they behave the same on rc.3, and no code changed ([Stage69 closure](docs/STAGE69_CLOSURE.md)).
- The Stage32 impairment matrix, S8 and S9 now also run over IPv6 (`chaos.py --family 6`). On `main` every cell matches its IPv4 verdict. Over an IPv6 path that drops Packet Too Big, encrypted TCP is reset after 60 s, while QUIC completes ([Stage72 closure](docs/STAGE72_CLOSURE.md)). Harness and docs only; no code changed.
- IPv6 peer-facing TCP sockets clamp the MSS to 1220, so encrypted and plain TCP survive IPv6 paths that drop Packet Too Big; IPv4 and dual-stack `[::]` listeners are unchanged. Under heavy jitter a routed IPv6 TCP hop is slower (S3-P5, accepted as a limit) ([Stage73 closure](docs/STAGE73_CLOSURE.md)). Not in any tagged candidate.

## 1.0.0-rc.3

Candidate refresh incorporating post-rc.2 fixes and validation through
Stage56, the Quinn security remediations, the Stage65 serde_json advisory
update, and current release documentation.
See [release notes](RELEASE_NOTES_1.0.0-rc.3.md) and the [Stage64 candidate audit](docs/STAGE64_RC3_CANDIDATE_AUDIT.md). The frozen rc.1 and rc.2 artifacts are unchanged.

## 1.0.0-rc.2

Architecture-complete candidate (Stage33) after Stage22R–32: named
services, Pack-only discovery, one-relay routing, provider failover,
7-of-10 governance with admission, activation and sync, death, retirement
and the Tombstone, automatic governance sync, and the Stage32 robustness
fixes (F1, F4, F5). rustls 0.23.46 remediates four advisories; quinn
0.11.12 / quinn-proto 0.11.18, rustls-webpki 0.103.16 and
webpki-root-certs 1.0.10 remediate seven more; tokio 1.52.3's
RUSTSEC-2026-0386 warning is accepted. See the
[release notes](RELEASE_NOTES_1.0.0-rc.2.md).

## 1.0.0-rc.1

First formal Linux x86_64 release candidate after Stage9–20 security,
operational, packaging and adversarial-soak certification. See
[release notes](RELEASE_NOTES_1.0.0-rc.1.md) and [Stage21 audit](docs/STAGE21_RC1_AUDIT_FREEZE.md).

Before publication, the Stage21 advisory gate detected RUSTSEC-2026-0285 on
rustls 0.23.40. The separately certified Stage20S remediation pins rustls
0.23.45 and rustls-webpki 0.103.15. The fixed release candidate intentionally
rejects the malformed TLS 1.3 encryption-level transition. See the
[Stage20S security record](docs/STAGE20S_RUSTLS_2026_0285_REMEDIATION.md).
