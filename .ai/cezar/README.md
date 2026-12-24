# WerewolfProxy: Codex + Claude Code orchestration (Cezar v2)

This workflow bundle lives in `.ai/cezar/` on `main` once its configuration PR is merged.
It follows Cezar v2 workflow syntax (`.ai/cezar/workflows/*.yaml`).

## Installation in a local WerewolfProxy checkout

1. Ensure `codex`, `claude`, `cargo`, `rustc`, `python3`, `git`, `gh` and Node.js 20+ are installed and authenticated as appropriate.
2. Copy the bundle's `.ai/cezar/` directory into a **new configuration branch**. Review it and submit it as a separate PR; merge that configuration PR into `main` before running Cezar, so each generated task worktree contains the same workflow and guard scripts.
3. Run `git fetch origin` and confirm your local `main` includes the configuration. Then launch Cezar from the repository checkout.
4. Test `bash .ai/cezar/checks/wwp-preflight.sh` from a **clean task worktree**; use `bash .ai/cezar/checks/wwp-verify.sh fast` manually to confirm the local toolchain.
5. Use `CEZ_CODEX_NETWORK=0 npx cezar-run` from the repository. Pick `werewolf-codex-claude` in Workflows and start a small, approved task.
6. The task implementation branch is created by Cezar. The workflow opens a **draft** PR only after Rust checks, read-only Claude review and disposable full gates pass. It waits for GitHub CI and then requests your review; it never merges.

## Critical design constraints

- **Default workflow is for routine, approved feature/fix work.** Protected contract, release, dependency, packaging, CI and governance changes are deliberately blocked by `wwp-policy.sh`.
- Frozen `v1.0.0-rc.2` and `v1.0.0-rc.3` must remain unchanged. Stage32/34/38 exclusions are **not** converted to passing certification by routine tests.
- Production Dens, real peer keys, root-owned services, real WAN tests and destructive lifecycle operations must never be accessed or invoked automatically.
- The test integration scripts create fresh identities in disposable temporary directories. Do not supply `--keep-temp`: it retains private keys.
- Cezar currently defaults Codex to **danger-full-access** in auto mode. `CEZ_CODEX_NETWORK=0` selects network-blocked workspace-write, but **is not a comprehensive security boundary**. Run Cezar under a dedicated user or isolated VM/container with no production secrets, SSH agent, production credentials, privileged Docker socket or writable live-node paths. Test the sandbox before trusting it.
- Claude's read-only review uses `allowedTools` and `bashAllowlist`; these are tool restrictions, not a guarantee against all shell or filesystem misuse.
- Cezar's GitHub PR creation requires authenticated `gh` and network access at the Cezar orchestration layer. The Codex sandbox's network restriction does not prevent an orchestrator-created draft PR.
- Complete gate logs are stored with 0700 directory permissions outside the worktree in `~/.local/state/werewolf-ai-gates`; their printed summaries are what the agent sees. Do not attach private raw lab logs without reviewing them.
- Run Stage12/Stage20/Stage32/Stage34/Stage38/Stage39 specialised certification campaigns separately whenever their actual contracts or changed code paths require them. This workflow is **not** a release certification process.

## How the graph behaves

1. Preflight ensures prerequisites and a clean non-main branch.
2. Codex implements a bounded task.
3. The policy gate blocks protected changes.
4. Rust fmt, clippy and unit tests run.
5. Claude independently reviews git diffs and relevant security contracts, and returns `approve`, `changes`, or `blocked`.
6. If needed, Codex gets at most two repair attempts, then the checks and review rerun.
7. A release build, Python integration tests and 10 disposable laboratory gates run.
8. Cezar commits, creates a draft PR, waits up to 60 minutes for GitHub checks and requests your review.
9. No automatic merge, tag, release or live deployment is in the graph.

## Manual smoke test before enabling real agents

Cezar supports `CEZ_DRY_RUN=1 npx cezar-run`, which uses mock agents; graph simulation in its workflow editor verifies graph wiring but does not run real Rust code. This is a schema and orchestration smoke test, not a security or regression validation.

## Known constraints

- The protected-path gate is conservative and intentionally stops tasks touching `Cargo.lock`, all Cargo manifests, `.github`, `contracts`, `packaging`, `docs/V1_*`, `docs/STAGE*`, the workflow itself and `scripts/`.
- The guard prevents accidental mistakes but is not tamper-proof against an agent with shell/write access. Use branch protections and an isolated host with least privilege.
- The default full gate can be slow. Budget human time and compute; no aggressive recursive retries.
- Cezar may change its workflow schema. This file targets the **v2 graph** format checked against the published repository documentation on 2026-11-03.
- No claim is made that unexecuted acceptance gates have passed on your Debian machine.
