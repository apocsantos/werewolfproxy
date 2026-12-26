# Stage70 — Diagnosis of the Stage69 P3 findings 2 and 4

**Status (2026-12-26): plan fixed; runs not started.** Diagnostic only:
nothing here certifies, reclassifies or changes a verdict, a rule, the
harness or the code.

## Owner decisions (2026-12-26)

On the [Stage69 M1 record](STAGE69_MAIN_READINESS.md) (PR #222, merged):

- **Finding 1 (S1-P3, encrypted TCP crawled to the bound): accepted** as
  the documented P3 limit ("end early or crawl").
- **Findings 2 (S2-P3) and 4 (S4-P3): diagnose.**
- Finding 3 (S3-P3 better than certified) needs no decision.

## Questions

- **Q2a.** Does the S2-P3 silent stall (QUIC: no echo for the last 30 s
  or more of the 120 s bound, and no reset) also happen on the frozen
  rc.3 binary, and how often on each build?
- **Q2b.** In a stall, where is the data: in A's local socket (the
  client to Fang leg), in flight on the QUIC connection (packets on A's
  link, each direction), or at B (the target connection to the echo)?
- **Q4a.** Does an S4-P3 encrypted-TCP session that does not end within
  the 20 s open bound also happen on rc.3, and how often on each build?
- **Q4b.** For such a session, which phase took the time: TCP connect,
  TLS, the challenge, OPEN and ACK, or the 1 KiB echo after the ACK?

## Method (fixed before any run)

- Tool: `tests/integration/stage70_p3_diag.py`, committed with this plan.
  It reuses the Stage32 sandbox and the cells' exact workloads (seeds
  3010, 3020, 3030; S2: 32 MiB QUIC Fang, 120 s bound; S4: 50 QUIC then
  50 encrypted-TCP sessions of a 1 KiB echo, 20 s bound; P3 on A's link;
  35 s settle). The harness is unchanged between rc.3 and `main`.
- Added: a header-only capture of A's link per run, `ss -tniH` on A and B
  every 0.5 s, and for S4 every session's outcome and wall-clock times.
- Builds, alternated round by round (main, rc3, main, …):
  - `main`: `werewolfd` `fbc7d174…1673`, `werewolfctl` `79a63263…d2f2`
    (Stage69 M1);
  - `rc3`: the frozen archive's `werewolfd` `c99f9cac…d84c`,
    `werewolfctl` `fc1cc8ae…f1d9`.
- Rounds: S2 20 (10 per build, 30 runs each); S4 20 (10 per build, 30
  runs, 1,500 encrypted-TCP sessions each).
- Classes:
  - S2 run: COMPLETE; EARLY_END (an error before the bound); CRAWL (at
    the bound, an echo in the final 30 s); SILENT_STALL (at the bound,
    no echo in the final 30 s, or none at all).
  - S4 session: OVER (not ended within 20 s); LONG (ended after more
    than 15 s); ordinary.
- Reading: counts per build are reported as they are. With these
  sample sizes a difference between builds is only called a difference
  if one build shows the class and the other shows none; otherwise the
  rates are reported without a comparison claim (Stage38: no validated
  comparative method at these sizes).

## Results

Not yet run.
