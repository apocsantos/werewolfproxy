# WerewolfProxy 1.0.0-rc.3

Status: private Linux x86_64 release candidate under audit. This candidate
incorporates the development changes merged after the frozen 1.0.0-rc.2
candidate. It is not a public release. The rc.1 and rc.2 tags and archives
remain unchanged.

## Scope

The target remains `x86_64-unknown-linux-gnu`, tested on Debian 13.6 with
glibc 2.41. All rc.2 CLI, wire, persistence and security boundaries remain
in force unless a change is described in the included contracts and stage
records.

Changes since rc.2 include:

- bounded liveness for receiver target connections and explicit QUIC
  initiator resource limits;
- bounded Fang acceptance, source fairness, reserved peer shares and
  reclamation of useful idle sessions under local and global pressure;
- IPv6 support, bounded address fallback, improved Fang failure visibility,
  QUIC setup retry and bounded refused-address probing;
- fresh hostname resolution for new QUIC connections;
- an optional local Unix-domain Fang endpoint with native peer UID checks;
- Quinn security remediations to `quinn-proto` 0.11.19 and `quinn-udp`
  0.5.16, and `serde_json` 1.0.157 and `pin-project-lite` 0.2.19 (Stage65:
  RUSTSEC-2026-0649/0650/0659 and a yanked release); the rest of the locked
  graph is recorded in the SBOM and candidate audit.

The archive includes the v1 contracts, threat model, security properties,
the full stage history and security records. Repository status/index pages
and the Stage64 audit of this archive remain in the source tree.

## Security status

The current RustSec audit uses the database snapshot recorded in the
Stage64 candidate audit. The release build uses stable Rust and the locked
dependency graph. Two advisories have explicit, narrow dispositions:

- RUSTSEC-2026-0386 for Tokio 1.52.3 remains accepted under the prior
  Stage33 analysis;
- RUSTSEC-2026-0620 for `curve25519-dalek` 4.1.3 is ignored only for the
  supported stable build, which does not select the affected nightly
  AVX-512 backend. Custom nightly/AVX-512 builds are outside this finding's
  disposition.

The Stage50 Quinn remediations, Stage62 conditional advisory assessment and
Stage65 serde_json update are included in `docs/`. This audit is dated evidence for this candidate;
it makes no claim about future advisories.

## Known limits

- Stage34 routed QUIC under the S3-P2 loss profile remains **EXCLUDED**.
  No dependency candidate has yet passed its exact-sequence regression
  check; an open upstream change is not evidence of a fix.
- Stage38 comparative liveness certification remains suspended. The
  historical S2-P4 and other exclusions remain as recorded.
- Only Linux x86_64 is certified. A real-WAN check of the relay-to-target
  path remains unavailable; sandbox results do not replace it.
- There is no anonymity or cover traffic, automatic route discovery, or
  automatic transport return to a preferred transport. See
  `KNOWN_LIMITATIONS.md` for the complete current list.

## Upgrade

The rc.2 archive is frozen and available only as recorded in the Stage33
candidate audit. This candidate's upgrade check from rc.2 is a release gate;
the candidate is not ready to freeze until that check and the Stage64 gates
pass. Back up the complete Den before upgrading. Applying a governance
genesis is irreversible, and an rc.2 binary refuses a governed schema-2 Den.

## Validation status

The dated advisory snapshot, dependency inventory, reproducible archive
digests and gate results are recorded in the source repository's Stage64
candidate audit.
