# Stage62 — curve25519-dalek AVX-512 advisory assessment

**Date:** 2026-11-30

**Disposition:** RUSTSEC-2026-0620 does not affect the project's supported
stable-toolchain build configuration. The finding is ignored by `cargo audit`
for that configuration only. This does not claim that arbitrary nightly or
custom-feature builds are unaffected.

## Finding and dependency path

A fresh RustSec database scan at commit
`8cfccd2c20916f01964332b40623bc7cb8e1f211` loaded 1,591 advisories and found
RUSTSEC-2026-0620 in the locked `curve25519-dalek` 4.1.3. The lockfile path is
through `ed25519-dalek` 2.2.0 and `x25519-dalek` 2.0.1; both are used by
production crates. The scan covered 208 locked dependencies. It also reported
that the crates.io index could not be refreshed because Cargo could not obtain
the package-cache lock; this does not affect the recorded advisory database
revision or the vulnerability result.

The advisory identifies an arithmetic error in the AVX-512 backend. For
versions 4.0.0–4.1.3, that backend requires a nightly compiler and a runtime
CPU with `avx512ifma` and `avx512vl`. The advisory states that the serial,
Fiat, and AVX2 backends are unaffected, as is x-only multiplication used by
X25519. See the [RustSec record](https://rustsec.org/advisories/RUSTSEC-2026-0620)
and the upstream [Dalek issue #934](https://github.com/dalek-cryptography/curve25519-dalek/issues/934).

## Supported build configuration

- Hosted Rust CI installs the stable toolchain.
- The release builder invokes the installed stable Cargo toolchain and rejects
  caller-provided `RUSTFLAGS` and `CARGO_ENCODED_RUSTFLAGS`. Its only added
  flags remap source paths; it does not enable a backend cfg or target feature.
- The advisory's activation conditions for the locked 4.1.3 version require
  nightly plus AVX-512 support. The supported build therefore does not select
  the affected backend.

This is a configuration-specific applicability assessment. A consumer who
builds with nightly and AVX-512 enabled is outside it and may be affected.

## Audit disposition and removal criteria

`.cargo/audit.toml` ignores only RUSTSEC-2026-0620, with this record as its
rationale. Keep the existing `--deny warnings` gate for other advisories.
Remove this exception when the lockfile moves to `curve25519-dalek` 5.1.0 or
later, or reassess it before any change to the supported compiler/backend
configuration. Upstream identifies 5.1.0 as the patched release in
[issue #934](https://github.com/dalek-cryptography/curve25519-dalek/issues/934).

The patched release is on the 5.x line. Moving the two direct Dalek
integrations to their 3.x lines also changes their `rand_core` dependency to
0.10 and removes `Zeroize` trait implementations for X25519 secret types.
That is a separate cryptographic dependency migration; this disposition does
not attempt it because the supported stable build does not activate the
advisory's affected backend.

No advisory-ignore entry was broadened, no runtime source or dependency was
changed, and no release artifact was rebuilt by this assessment.
