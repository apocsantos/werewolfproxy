# Documentation index

## Start here

- [README](../README.md)
- [Two-node quickstart](../QUICKSTART.md)
- [Install and upgrade guide](../packaging/INSTALL.md)
- [Security reporting](../SECURITY.md)
- [Known limitations](../KNOWN_LIMITATIONS.md)
- [Release notes](../RELEASE_NOTES_1.0.0-rc.1.md)
- [Current status](STATUS.md)
- [Architecture and final objective](ARCHITECTURE.md)
- [Transport architecture](../TRANSPORT_ARCHITECTURE.md)
- [Session-end signalling proposal](SESSION_END_SIGNALLING_PROPOSAL.md) (approved; gaps 1–3 fixed)
- [Stage24 FindNode design](STAGE24_FINDNODE_DESIGN.md) (Phase 1 implemented, WAN checked), [RPC wire spec](STAGE24_FINDNODE_RPC_WIRE_SPEC.md) (approved) and [discover CLI](V1_CLI_CONTRACT.md#stage24-extension-discovery)
- [Stage25 service discovery design](STAGE25_SERVICE_DISCOVERY_DESIGN.md) (implemented, WAN checked) and [`services` RPC wire spec](STAGE25_SERVICES_RPC_WIRE_SPEC.md) (implemented)
- [Stage26 multi-hop routing design](STAGE26_MULTIHOP_ROUTING_DESIGN.md) (implemented, WAN checked)
- [Stage27 provider selection design](STAGE27_PROVIDER_SELECTION_DESIGN.md) (implemented, WAN checked)
- [Stage28 governance and lifecycle survey](STAGE28_GOVERNANCE_SURVEY.md) (decisions accepted) and [statement spec](STAGE28_GOVERNANCE_STATEMENT_SPEC.md) (approved)
- [Stage29 admission and activation design](STAGE29_ACTIVATION_DESIGN.md) (decisions accepted, WAN checked) and [statement addendum](STAGE29_GOVERNANCE_ADDENDUM_SPEC.md) (implemented), [`governance` RPC spec](STAGE29_GOVERNANCE_RPC_WIRE_SPEC.md) (implemented)
- [Stage30 lifecycle, death and Tombstone survey](STAGE30_LIFECYCLE_SURVEY.md) (decisions accepted) and [death, retirement and Tombstone spec](STAGE30_LIFECYCLE_SPEC.md) (approved, implemented, real-host checked)
- [Stage31 automatic governance sync survey](STAGE31_AUTO_SYNC_SURVEY.md) (decisions accepted) and [spec](STAGE31_AUTO_SYNC_SPEC.md) (approved, implemented, real-host checked)
- [Stage32 robustness survey](STAGE32_ROBUSTNESS_SURVEY.md) (decisions accepted), [campaign spec and network record](STAGE32_ROBUSTNESS_SPEC.md) and [time record](STAGE32_TIME_CERTIFICATION.md) (complete); fixes [F1](STAGE32_F1_SETUP_RETRY.md), [F4](STAGE32_F4_NODELAY.md), [F5](STAGE32_F5_QUIC_CONFIRM.md)
- [Stage33 CLI architecture-complete candidate survey](STAGE33_CLI_CANDIDATE_SURVEY.md) (decisions accepted)


## v1 contracts

Frozen for 1.0.0-rc.1 and extended additively on `main` since; the CLI
contract is consolidated for the 1.0.0-rc.2 candidate.

- [Threat model](V1_THREAT_MODEL.md)
- [Security properties](V1_SECURITY_PROPERTIES.md)
- [Wire contract](V1_WIRE_CONTRACT.md)
- [Persistence contract](V1_PERSISTENCE_CONTRACT.md)
- [CLI contract](V1_CLI_CONTRACT.md)
- [Linux service contract](V1_LINUX_SERVICE.md)
- [Cryptographic inventory](V1_CRYPTOGRAPHY.md)

## Certification records

- [Stage20S RUSTSEC-2026-0285 remediation](STAGE20S_RUSTLS_2026_0285_REMEDIATION.md)
- [Stage21 RC1 audit and freeze](STAGE21_RC1_AUDIT_FREEZE.md)
- [Stage33 rustls 0.23.46 remediation](STAGE33_RUSTLS_0_23_46_REMEDIATION.md)
- [rustix 1.1.6 remediation, RUSTSEC-2026-0486 (after rc.2)](RUSTIX_1_1_6_REMEDIATION.md)
- [Stage49 QUIC refusal closure](STAGE49_CLOSURE.md) (dependency blocker resolved by Stage50)
- [Stage50 dependency security closure](STAGE50_CLOSURE.md), [trial validation](STAGE50_DEPENDENCY_TRIAL.md) and [original survey](STAGE50_DEPENDENCY_SECURITY_SURVEY.md) (merged on `main`; frozen releases unchanged)
- [Stage51 Git-hook cleanup](STAGE51_GIT_HOOK_CLEANUP.md) (routine pushes use local fast checks)
- [Stage52 hostname refresh closure](STAGE52_CLOSURE.md) (runtime and regression merged on `main`; frozen releases unchanged)
- [Stage52 QUIC hostname freshness design](STAGE52_QUIC_DNS_FRESHNESS_SURVEY.md) (historical baseline reproduction and approved contract)
- [Stage52 M2 hostname refresh](STAGE52_M2_HOSTNAME_REFRESH.md) (merged implementation and resolver capacity checks)
- [Stage52 M3 regression](STAGE52_M3_REGRESSION.md) (merged resolver faults, saturation and transport controls)
- [Stage53 peer-session share closure](STAGE53_CLOSURE.md) (M1–M4 merged; frozen releases unchanged)
- [Stage53 shared peer-quota fairness](STAGE53_PEER_QUOTA_FAIRNESS_SURVEY.md) (historical baseline reproduction and reviewed admission design)
- [Stage53 M2 reserved peer-session shares](STAGE53_M2_PEER_QUOTA_ADMISSION.md) (merged runtime and admission/commitment controls)
- [Stage53 M3 regression](STAGE53_M3_REGRESSION.md) (merged membership, routed contention and transport/resource controls)
- [Stage54 idle peer-share closure](STAGE54_CLOSURE.md) (M1–M4 merged; frozen releases unchanged)
- [Stage54 smaller-share idle admission](STAGE54_IDLE_PEER_SHARE_SURVEY.md) (historical baseline reproduction and reviewed policy)
- [Stage54 M2 bounded idle reclamation](STAGE54_M2_IDLE_RECLAMATION.md) (merged runtime and commitment/cleanup controls)
- [Stage54 M3 idle regression](STAGE54_M3_REGRESSION.md) (merged boundaries and broader regression)
- [Stage55 global idle admission](STAGE55_GLOBAL_IDLE_ADMISSION_SURVEY.md) (production-cap baseline reproduction and policy proposal)
- [Stage55 M2 global idle reclamation](STAGE55_M2_GLOBAL_RECLAMATION.md) (candidate ownership, release and deadline controls)
- [Stage55 M3 full-cap regression](STAGE55_M3_REGRESSION.md) (routed, concurrent and retained regression campaign)
- [Stage55 closure](STAGE55_CLOSURE.md) (M1–M4 merged; frozen releases unchanged)
- [Stage56 local Fang identity survey](STAGE56_LOCAL_FANG_IDENTITY_SURVEY.md) (M1 source review; per-user fairness requires a new local identity interface)
- [Stage56 M2 optional Unix endpoint design](STAGE56_M2_LOCAL_UNIX_DESIGN.md) (accepted and implemented)
- [Stage56 M3 Linux Unix endpoint](STAGE56_M3_UNIX_ENDPOINT_IMPLEMENTATION.md) (merged)
- [Stage56 M4 Unix transport regressions](STAGE56_M4_UNIX_TRANSPORT_REGRESSION.md) (five Fang paths and native UID check)
- [Stage56 closure](STAGE56_CLOSURE.md) (M1–M4 merged; Linux scope and remaining limits)
- [Hosted CI coverage](CI_COVERAGE_SPEC.md) (Python unit and disposable acceptance suites implemented in PR #185)
- [Stage58 routed QUIC gap-buffer follow-up survey](STAGE58_QUIC_GAP_BUFFER_SURVEY.md) (upstream lead identified; S3-P2 remains excluded)
- [Stage62 curve25519-dalek AVX-512 advisory assessment](STAGE62_CURVE25519_DALEK_AVX512_AUDIT.md) (conditional advisory; official stable build unaffected)
- [Stage65 serde_json advisory remediation](STAGE65_SERDE_JSON_ADVISORIES.md) (serde_json 1.0.157, pin-project-lite 0.2.19; advisories not reachable in the supported build)
- [Stage66 Tokio update survey](STAGE66_TOKIO_LTS_SURVEY.md) (decisions accepted 2026-12-24: Tokio 1.53.4 LTS)
- [Stage66 Tokio 1.53.4 trial spec](STAGE66_TOKIO_SPEC.md) (K1–K7, approved with C2 and the stop rule)
- [Stage66 Tokio 1.53.4 trial record](STAGE66_TOKIO_TRIAL.md) (2026-12-24: integrated, reading (b), risk accepted in writing; Tokio 1.53.4 on `main`)
- [Stage67 transport fallback and return survey](STAGE67_TRANSPORT_FALLBACK_SURVEY.md) (decisions accepted 2026-12-24: 0a–7a as recommended)
- [Stage67 M1 reproduction](STAGE67_M1_REPRODUCTION.md) (CONFIRMED: UDP-blocked QUIC Fang fails every session at 5 s, `dial` class; unknown transport values silently mean QUIC)
- [Stage67 M2 transport fallback](STAGE67_M2_FALLBACK.md) (PASS: `quic,tcp` per-connection fallback, skip window and return, strict transport values; 530 tests, ci-local 15/15)
- [Stage67 M3 regression](STAGE67_M3_REGRESSION.md) (PASS: S8 3/3, Stage32 selection cells 9/9, Stage12 and Stage18)
- [Stage67 closure](STAGE67_CLOSURE.md) (CLOSED 2026-12-25: M1–M4 on `main`; not in rc.3; not checked over a real WAN)
- [Stage68 transport race survey](STAGE68_TRANSPORT_RACE_SURVEY.md) (race the two transports of a list before OPEN, removing the 5 s first-connection cost; decisions accepted 2026-12-25: 0a–7a and D8 as recommended)
- [Stage68 M1 measurement](STAGE68_M1_MEASUREMENT.md) (COMPLETE: blocked-UDP first connection and each probe cost 5.0 s; a connection closed before OPEN is unlogged, released at once, held ones closed by the receiver at 5 s; no receiver change needed)
- [Stage68 M2 race](STAGE68_M2_RACE.md) (PASS: transport phases raced with a 250 ms head start, OPEN on the winner only; blackholed first session 0.26 s instead of 5.0 s; 537 tests, ci-local 15/15)
- [Stage68 M3 regression](STAGE68_M3_REGRESSION.md) (PASS: S8 3/3 with the first blackholed session 0.26 s, new S9 3/3, Stage32 selection cells 9/9, Stage12 and Stage18)
- [Stage68 closure](STAGE68_CLOSURE.md) (CLOSED 2026-12-25: M1–M4 on `main`; not in rc.3; not checked over a real WAN)
- [Stage69 main readiness survey](STAGE69_MAIN_READINESS_SURVEY.md) (full re-check of `main` against every certified verdict before any rc.4; decisions accepted 2026-12-25: 0a–5a as recommended)
- [Stage69 M1 sweep](STAGE69_MAIN_READINESS.md) (NOT READY pending owner decisions on findings 1, 2, 4: 42 of 46 network cells and every other check match; four burst-loss (P3) findings, no crash, mismatch, downgrade, fence or leak failure)
- [Stage70 P3 diagnosis](STAGE70_P3_DIAGNOSIS.md) (A/B of S2-P3 and S4-P3 against the frozen rc.3 binary: finding 4 the same on rc.3, TCP retransmission backoff; finding 2 silent stall 4 on `main` and 0 on rc.3 in 30 runs each, long silences on both, not established as a regression)
- [Stage71 S2-P3 send side](STAGE71_S2_SEND_SIDE.md) (finding 4 accepted as the P3 limit; finding 2 diagnosed further: counters before and after netem on both ends, plan fixed before any run; result: silent stall on both builds, A never quiet, the loss is in the network; finding 2 accepted)
- [Stage69 closure](STAGE69_CLOSURE.md) (CLOSED 2026-12-26: READY WITH FINDINGS; findings 1, 2 and 4 accepted as the P3 limit)
- [Stage72 IPv6 impaired survey](STAGE72_IPV6_IMPAIRED_SURVEY.md) (decisions accepted 2026-12-26: the Stage32 matrix, S8/S9 and Stage44 scenarios over IPv6; path-MTU cells; harness family option with the IPv4 path proven unchanged)
- [Stage72 M1 harness](STAGE72_M1_HARNESS.md) (PASS: `chaos.py --family 6`, IPv4 commands identical 513 of 513, selection cells 9 of 9 on IPv4, IPv6 smoke 3 of 3)
- [Stage72 M2 IPv6 sweep](STAGE72_IPV6_IMPAIRED.md) (all 46 network cells match their IPv4 verdicts; S8/S9 PASS 3/3; Stage44 13 scenarios × 3 rounds; path-MTU black hole stalls encrypted TCP until the 60 s reset, QUIC completes)
- [Stage72 closure](STAGE72_CLOSURE.md) (CLOSED 2026-12-27: IPv6 matches every certified IPv4 verdict; both M2 notes accepted; path-MTU black hole limit recorded; Stage69 finding 3 corrected)
- [Stage73 TCP path-MTU survey](STAGE73_TCP_PMTU_SURVEY.md) (decisions accepted 2026-12-27: clamp `TCP_MAXSEG` to 1220 on IPv6 peer-facing sockets so encrypted and plain TCP survive PTB black holes; probe shows either end alone suffices)
- [Stage73 M1 clamp](STAGE73_M1_CLAMP.md) (merged #231; `[::]` kept unclamped: `TCP_MAXSEG` 1220 on IPv6 dials and the session listener; IPv4 and dual-stack `[::]` listeners unchanged; 541 tests, ci-local 15/15)
- [Stage73 M2 verification](STAGE73_TCP_PMTU.md) (merged #232; S3-P5 accepted as a limit: M-BH encrypted and plain TCP now complete 3/3 with PTB dropped; IPv6 MSS 1428→1208, IPv4 1448 unchanged; IPv4 9/9, S8/S9 both families; finding: S3-P5 TCP hop slower, harness FAIL vs certified EXCLUDED F3)
- [Stage73 closure](STAGE73_CLOSURE.md) (CLOSED 2026-12-27: IPv6 TCP MSS 1220 on `main`; encrypted and plain TCP survive PTB black holes; IPv4 unchanged; S3-P5 slowdown accepted as a limit)
- [Stage74 rc.4 pre-audit survey](STAGE74_RC4_PREAUDIT_SURVEY.md) (for owner review: a dry run of the Stage64-form audit on `main` before the Quinn check; finds the CLI contract behind `main` on transport lists, untested up/downgrade with lists, and rc.3 release metadata)
- [Stage64 1.0.0-rc.3 candidate audit](STAGE64_RC3_CANDIDATE_AUDIT.md) (frozen as `v1.0.0-rc.3`; private, not published)

The current Stage21 release uses the Stage20S-certified dependency graph:
rustls 0.23.45 and rustls-webpki 0.103.15. Earlier stage reports retain the
dependency versions and lockfile digests used at their original certification
dates; they are historical records, not the current resolved release graph.

Stage 9–20 reports are retained under docs/STAGE*.md. The final RC audit,
dependency/license review, release artifact hashes and tag record are in
[Stage21 audit and freeze](STAGE21_RC1_AUDIT_FREEZE.md).

## Post-RC1 operational validation

- [Stage22 private operational validation](STAGE22_PRIVATE_OPERATIONAL_VALIDATION.md)
- [Stage22R HC02 encrypted TCP full-duplex](STAGE22R_HC02_LOCAL_CANDIDATE.md)
- [Stage22R QUIC real-WAN](STAGE22R_QUIC_WAN_CERTIFICATION.md)
- [Stage22R D01 receiver restart](STAGE22R_D01_RECEIVER_RESTART_CERTIFICATION.md)
- [Stage22R D02 initiator restart](STAGE22R_D02_INITIATOR_RESTART_CERTIFICATION.md)
- [Stage22R D03 initiator hard crash](STAGE22R_D03_HARD_CRASH_CERTIFICATION.md)
- [Stage22R D04 receiver hard crash](STAGE22R_D04_RECEIVER_HARD_CRASH_CERTIFICATION.md)
- [Stage22R D05A hard path loss](STAGE22R_D05A_HARD_PATH_LOSS_CERTIFICATION.md)
- [Stage22R D05B temporary blackhole](STAGE22R_D05B_TEMPORARY_BLACKHOLE_CERTIFICATION.md)
- [Stage22R D06 repeated loss and recovery](STAGE22R_D06_REPEATED_LOSS_RECOVERY_CERTIFICATION.md)
- [Stage22R D07 target failure](STAGE22R_D07_TARGET_FAILURE_CERTIFICATION.md)
- [Stage22R D08 resource pressure](STAGE22R_D08_RESOURCE_PRESSURE_CERTIFICATION.md)
- [Stage22R D09 storage faults](STAGE22R_D09_STORAGE_FAULT_CERTIFICATION.md)

## History

- [Pre-RC status snapshot](history/STATUS_PRE_RC.md)
- [Archived legacy scripts and support bundles](../archive/README.md)
