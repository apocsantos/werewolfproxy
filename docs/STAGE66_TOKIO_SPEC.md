# Stage66 — Tokio 1.53.4 trial specification

**Status (2026-12-24): for owner approval. Docs only.** This pre-registers
the trial of the [Stage66 survey](STAGE66_TOKIO_LTS_SURVEY.md) decisions
(1a, 2a, 3a, 4a, 5a). No dependency, code or audit-configuration change has
been made. Tokio stays at 1.52.3 on `main` until the integration step (§8).
Items **K1–K7** need approval. K3 goes beyond the survey's wording; see the
note there.

## K1 — Candidate

- Isolated worktree at `target/stage66-tokio/wt` (in the repository's
  `target/`, not `/tmp` or the scratchpad), on a local branch
  `stage66/tokio-1.53.4` cut from `main` after this spec merges. The branch
  is not pushed until the owner decides (§7).
- Commits, in this order:
  1. `fix(deps): tokio 1.53.4`: `cargo update -p tokio --precise 1.53.4`.
     **Abort** if anything other than `tokio` changes in `Cargo.lock`. The
     2026-12-24 dry run showed tokio only.
  2. `test:` the Stage12 Quinn proof pin from `=1.52.3` to `=1.53.4`, and
     that lockfile updated the same way (tokio only).
  3. `fix(audit):` remove `RUSTSEC-2026-0386` and its comment from
     `.cargo/audit.toml`. `RUSTSEC-2026-0620` stays.
- Manifests keep `tokio = "1"` (decision 3a). No Werewolf source changes.
- Recorded: `Cargo.lock` SHA-256, the Linux `cargo tree` diff for
  `werewolfd`/`werewolfctl` (expected to differ only in tokio), and the
  certification-build `werewolfd` SHA-256 that `chaos.py` reports.

## K2 — Layer A: build, audit and functional gates

All of these must pass. A failure **rejects** the candidate (survey 2a,
step 4).

| # | Gate | Command / criterion |
|---|---|---|
| A1 | Advisories | `cargo audit --deny warnings --no-fetch --db <pinned copy>` for the workspace and both Stage12 proof locks (`--file`, run from the repository root). 0 vulnerabilities, 0 warnings, **no 0386 entry in the ignore list**. The database commit is recorded. |
| A2 | Negative check | With the 0386 entry put back temporarily, the result is unchanged (the entry is unused). With `0620` removed temporarily, the audit fails (the gate still bites). Both are restored before the next gate. |
| A3 | Format, lint | `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` |
| A4 | Rust tests | `cargo test --workspace --locked --offline`: every test passes, and the count is recorded (522 on `main` at Stage65). |
| A5 | Local CI | `scripts/ci-local.sh` full: 15 of 15 (Python unit, audit, acceptance, 12 lab gates) |
| A6 | Stage12 proofs | TLS matrix and Quinn proof, debug and release (the Stage12B11/C1 commands with `--target-dir target/stage12-*`): every check PASS |
| A7 | Stage18 CLI harness | `tests/stage18_cli/provisioning.py` on the candidate's release binaries, with a short `--tmp-parent` (`mktemp -d /tmp/s66.XXXX`; socket paths must fit SUN_LEN): 7 of 7 |

## K3 — Layer A: chaos cells other than S3-P2

`chaos.py` builds its certification binary from the worktree, and every
cell runs in its own `unshare -rmnp` sandbox. wolf-a, wolf-b, the VPS and
host `lo` are never touched; no daemon outside a sandbox is stopped or signalled.

- **C1, the QUIC subset from the survey:** `chaos.py network --cells
  S2:P0,S2:P1,S2:P2,S2:P5,S3:P0,S4:P0,S4:P2,S7:P2`
- **C2, proposed in addition (needs approval):** `chaos.py network --cells
  S1:P0,S1:P1,S1:P2,S1:P5,S5:P0,S5:P2,S6:P0,S6:P2` and `chaos.py time
  --cells T2:A,T2:B,T2:Y` (the `time` campaign ignores `--only`)

*Why C2:* the survey's "QUIC subset" was chosen for Quinn changes
(Stage33). Tokio sits under every transport. C2 adds the matching
encrypted-TCP direct cells, the control plane including automatic sync
timers (S5), fences during transfers (S6), and process stalls (T2), which
exercise Tokio's timers after a SIGSTOP. Without C2, the trial covers less
than Tokio touches.

**Verdicts:** use the Stage32 rules unchanged, including F3, the kernel-tail
rule and the leak bounds. A cell **passes** only if its historical
certified verdict holds:
- a cell certified PASS must PASS again;
- a cell that was EXCLUDED under a documented rule may be EXCLUDED only
  under that same rule, with the same signature.

Any FAIL, or an EXCLUDED reason not in the historical record for that cell,
**rejects** the candidate. Each cell's historical verdict and record are
listed in the trial record before results are compared.

## K4 — S3-P2: the TCP-hop run and its classification

- **Command:** `chaos.py network --cells S3:P2 --repeat 10`. That is 30 runs
  (seeds 2010/2020/2030 × 10), 512 KiB, the 120 s bound and the Stage34
  rules, all unchanged.
- **The QUIC hop is descriptive only.** S3-P2 stays EXCLUDED for the
  routed QUIC hop (quinn-proto, Quinn #2976). The QUIC-hop results are
  compared with Stage34/35 (seed 2030 setup resets, crawl), and any **new**
  QUIC failure kind is reported. It is not attributed to Tokio without
  evidence, and it is not a gate.
- **Each TCP-hop leg gets exactly one class**, decided in this order from
  the leg's JSON (`transfer`, `y_sockets_last`, `after_settle`):
  1. **Layer A violation (reject):** any wrong or out-of-order echoed byte,
     a daemon crash or leak beyond the Stage32 bounds, a downgrade, or any
     fence or control-plane failure.
  2. **PASS:** complete within the bound.
  3. **Kernel tail (EXCLUDED, existing rule):** `outer bound exceeded`,
     echo in order, and every leg socket toward A on Y is application-closed
     (`LAST-ACK`/`FIN-WAIT-1`/`CLOSING`) with send-q > 0.
  4. **`closewait_backpressure` (FAIL with that label, Stage38 D1):**
     `outer bound exceeded`, echo in order, more than 0 bytes received.
     Y's last sample shows the leg's socket toward A in **`CLOSE-WAIT` with
     send-q > 0**, and Y holds no socket toward B for that leg. No reset
     before the bound; all three daemons alive with no leak after settle.
     This is the shape traced in Stage37 and seen in Stage35 run 28.
  5. **Unclassified FAIL (reject):** anything else, including an early
     reset, a stall without the CLOSE-WAIT shape, or missing socket
     samples.
- **Decision rule (decision 2a):**
  - Class 1 or 5 in any leg: **reject**.
  - 0 class-4 legs: S3-P2's TCP hop meets the existing no-FAIL rule.
  - 1 or 2 class-4 legs: not a rejection. `liveness_comparison =
    NOT_EVALUATED`, and integration needs the owner's **written acceptance**
    of that residual liveness risk (§7).
  - **3 or more class-4 legs: STOP for owner review** (proposed). At the
    historical baseline rate of about 2% raw FAILs (3 in 150), 3 or more
    in 30 has a probability of about 2.2% under an independent-run binomial model.
    Seeing that many would be a signal, not luck. The owner then decides:
    reject, or a descriptive A/B (survey option 2c).
  - Kernel tails are counted and compared with Stage34/35 (0–2 per 30).
    They do not gate, as in Stage34.

## K5 — Order, stops and evidence

1. Run K2 (A1–A7), then K3 (C1, then C2 if approved), then K4. The trial
   stops at the first rejection. The later gates are recorded as not run
   (as in Stage35), never as passed.
2. Every run uses sandbox daemons only. No `--keep-temp` on key-generating
   harnesses.
3. Evidence stays outside Git, under `target/stage66-tokio/` and
   `target/stage32-chaos/results/<stamp>-*`. The trial record cites stamps,
   hashes and counts, not raw logs.
4. A run interrupted by host suspend, harness error or SUN_LEN-type
   environment failure is **invalid**. It is recorded and repeated, never
   counted as PASS (Stage38 D1 `run_validity`).

## K6 — Trial record

`docs/STAGE66_TOKIO_TRIAL.md` (docs only) records:
- the candidate's identity (K1);
- every gate with its command and result;
- the per-cell chaos verdicts against history;
- the S3-P2 per-leg classes;
- the five Stage38 D9 statuses: `advisory_resolved`, `layer_a_status`,
  `liveness_comparison`, `integration_decision` (left empty for the owner),
  and `release_certification` (none, decision 5a).

## K7 — Integration (after the owner's decision)

If the owner integrates, with written risk acceptance when K4 requires it,
one PR against `main` carries the K1 commits and then a docs commit:
- `KNOWN_LIMITATIONS.md` and `SECURITY.md` drop the 0386 exception text,
  and the dependency audit section is updated;
- STATUS and INDEX entries for Stage66;
- the trial record's `integration_decision` filled in.

`v1.0.0-rc.3` and earlier stay frozen on Tokio 1.52.3. Any rc.4 is a
separate decision.

## Not changed

The protocol, transport limits, `TCP_USER_TIMEOUT`, the Stage34 rules (120
s bound, 512 KiB, kernel tail, F3), the S3-P2 exclusion of the routed QUIC
hop, Stage38's suspended Layer B, and the 0620 exception.
