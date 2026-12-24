# Security reporting

WerewolfProxy 1.0.0-rc.3 is the current private Linux x86_64 release
candidate, frozen by the Stage64 candidate audit. The frozen 1.0.0-rc.2
archive remains unchanged. Please include
the version, platform, transport, relevant configuration shape, and a minimal
reproduction. Do not include Pelt private files, session secrets, TLS key
material, or application payloads.

For a private report, use the repository's GitHub Security Advisories
reporting flow from the repository Security tab when private vulnerability
reporting is available. Do not publish an exploitable issue before maintainers
have had a reasonable opportunity to assess it. If private reporting is
unavailable, the repository currently publishes no separate security email
address; use the repository issue tracker for non-sensitive reports and first
ask maintainers there for a private channel before sharing exploit details.

There is no stated bounty program. A report is not a promise of a response
time or coordinated-disclosure schedule.

## RC1 security history

The Stage21 prepublication advisory gate found RUSTSEC-2026-0285 in the
previously resolved rustls 0.23.40. No RC was published with that dependency.
Stage20S separately certified the remediation; the RC1 dependency graph uses
rustls 0.23.45 and rustls-webpki 0.103.15. The technical reproduction,
regression result, audit date and scope are recorded in the
[Stage20S remediation certification](docs/STAGE20S_RUSTLS_2026_0285_REMEDIATION.md).
This record describes the audit performed for that candidate and does not
make a claim about future advisories. The rc.2 audit is part of its Stage33
candidate audit. The rc.3 audit is maintained in the source repository and
applies only to that candidate's final release inputs; it is not included
inside the archive it audits.

## rc.2 security history

Before the rc.2 audit, four rustls advisories against 0.23.45
(GHSA-c8m5-c952-6cm4, GHSA-h2v8-394m-p7vv, GHSA-w44r-93j7-qv28,
GHSA-vp88-798v-h67f) were remediated by moving to rustls 0.23.46; see the
[Stage33 rustls remediation](docs/STAGE33_RUSTLS_0_23_46_REMEDIATION.md).
The candidate's advisory gate then reported five quinn-proto advisories
(RUSTSEC-2026-0338 to -0342), rustls-webpki RUSTSEC-2026-0382 and
webpki-root-certs RUSTSEC-2026-0383 (lockfile only); they were remediated
by moving to quinn 0.11.12 / quinn-proto 0.11.18, rustls-webpki 0.103.16
and webpki-root-certs 1.0.10. tokio's unsound-warning RUSTSEC-2026-0386
(`AsyncFd`, not used by anything shipped) is accepted, with tokio held at
1.52.3; see the
[Stage33 QUIC and webpki remediation](docs/STAGE33_QUIC_TLS_DEPS_REMEDIATION.md).

## Dependency remediation after rc.2

The 2026-11-13 audit found RUSTSEC-2026-0523/-0524 in quinn-proto
0.11.18 and RUSTSEC-2026-0538 in quinn-udp 0.5.14 (the latter explicitly
excludes Linux). Stage50 updated `main` to quinn-proto 0.11.19 and
quinn-udp 0.5.16 through owner-merged PR #159 on 2026-11-16. Workspace
and proof audits passed against RustSec snapshot `02e2517f`; the existing
Tokio exception is unchanged. The frozen rc.2 archive still has the old
graph. See the [Stage50 closure](docs/STAGE50_CLOSURE.md) for validation,
the hosted-CI billing block and remaining limits. This does not replace
or recertify the frozen release.

## rc.3 security status

Stage64 refreshes the RustSec audit for the rc.3 candidate after the
[Stage65 serde_json update](docs/STAGE65_SERDE_JSON_ADVISORIES.md)
(RUSTSEC-2026-0649/0650/0659; not reachable in the supported build). The frozen rc.3
build has narrow recorded exceptions for Tokio RUSTSEC-2026-0386 and the
conditional AVX-512 RUSTSEC-2026-0620. On `main` after Stage66, only the
0620 exception remains (below). See the
[Stage62 assessment](docs/STAGE62_CURVE25519_DALEK_AVX512_AUDIT.md). The
Stage64 candidate audit is maintained in the source repository and is not
included inside the archive whose contents it audits. Neither exception
applies to arbitrary custom nightly builds.

## Development security status after Stage66

[Stage66](docs/STAGE66_TOKIO_TRIAL.md) updates `main` to Tokio 1.53.4 (an
LTS line, supported to 2027-09), which fixes RUSTSEC-2026-0386. The 0386
entry is removed from `.cargo/audit.toml`, and `cargo audit --deny
warnings` is clean without it. The only remaining recorded exception is
RUSTSEC-2026-0620 (Stage62). The owner accepted in writing, on
2026-12-24, the residual liveness risk recorded in the trial: 2
`closewait_backpressure` stalls on the S3-P2 encrypted-TCP hop in 30
runs. `v1.0.0-rc.3` and earlier stay frozen on Tokio 1.52.3 with the
0386 exception, and this does not recertify them.
