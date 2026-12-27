# Stage72 survey — IPv6 under the Stage32 impairments

**Decisions accepted (2026-12-26):** the owner merged this survey (PR #226) and approved every recommendation, S72-D0a–D6. [M1](STAGE72_M1_HARNESS.md) records the harness, [M2](STAGE72_IPV6_IMPAIRED.md) the sweep, and the [closure](STAGE72_CLOSURE.md) the outcome (CLOSED 2026-12-27).

**Original status (2026-12-26): for owner review. Docs only.** No code, harness,
protocol, dependency or verdict change is proposed in this PR.

## Problem

IPv6 works on `main` in the sandbox. Stage44 (#129–#133) fixed the
QUIC endpoint family and the per-source share. It showed QUIC,
encrypted-TCP and plain-TCP Fangs, routed hops, discovery, sync and a
dual-stack receiver all working over unique-local addresses. Its 13
scenarios last ran in Stage46 M3 (2026-11-11), one round.

Since then, every network check has run on IPv4 only:

- **The Stage32 impairments have never run over IPv6.** Every Stage32
  cell, including Stage69's full sweep, uses `10.32.x.2` on the veths.
  `KNOWN_LIMITATIONS` lists "IPv6 … with the Stage32 impairments" under
  *Not run*.
- **Five stages that touch the dial path have never run over IPv6:**
  - Stage52, hostname refresh;
  - Stage66, Tokio 1.53.4;
  - Stage67, transport lists and fallback;
  - Stage68, the race;
  - Stage49, refused QUIC (IPv4 cells only).

  The Stage44 scenarios use single-transport Fangs, so no list,
  fallback or race has ever crossed IPv6.
- **Path MTU has never been exercised.** IPv6 routers do not fragment;
  a smaller link MTU is learned only from ICMPv6 *Packet Too Big*
  (PTB). Every Stage32 link is 1500 bytes. `main` sets no QUIC MTU
  option, so Quinn's defaults apply: a 1,200-byte initial MTU and MTU
  discovery up to 1,452. No check exists for either transport over a
  smaller link, or over a path whose PTB messages are dropped (a PMTU
  black hole).

## What exists

- `tests/integration/chaos.py`, the certified Stage32 harness:
  - a router namespace `r` and veth pairs, with `NODES = {'a':
    '10.32.1', …}`, `/24`s, `ip_forward` and a default route via `.1`;
  - netem on both ends of a node's link (`impair`);
  - a UDP-only variant (`udp_only=True`, used by S7, S8 and S9). Its
    classifier is `protocol ip … match ip protocol 17`, **which matches
    only IPv4.** Over IPv6 it would match nothing, and the UDP-only
    impairment, including S8/S9's UDP black hole, would silently not
    apply.
  - 14 places build a node's address as `f'{NODES[node]}.2:{PORT}'`
    or similar, which is invalid for an IPv6 address (it needs
    brackets). The client, Fang and target legs inside each node use
    `127.0.0.1`. Loopback is not impaired, so those legs stay as they
    are.
- `tools/stage44/ipv6.py`: the 13 IPv6 scenarios on `lo` (no router, no
  netem).
- `stage67_fallback.py` (S8) and `stage68_race.py` (S9) build on the
  `chaos` sandbox and its `udp_only` impairment.
- The host has IPv6 enabled (`disable_ipv6` 0). Stage44 confirmed that
  unprivileged namespaces can carry unique-local (ULA) addresses.
- The Stage69 network sweep took about 5.6 hours for 46 cells.

## Decisions

**S72-D0 — Do Stage72.**
- **0a (recommended):** yes, as M1–M3 below.
- 0b: no. Keep IPv6 at Stage44's functional level and record it as
  such for rc.4.

**S72-D1 — How the harness gets IPv6.**
- **1a (recommended):** add an address family to `chaos.py`
  (`--family 4|6`, default 4).
  - With family 6, each veth gets a ULA in its own `/64`
    (`fd32:0:0:1::2/64` and so on, router `::1`), with an IPv6 default
    route and IPv6 forwarding in `r`. Every address between nodes (listeners, contacts, relays, routed
    targets) is built through one helper that brackets IPv6.
    The UDP-only classifier also matches `protocol ipv6`, `ip6
    nexthdr 17`.
  - **The IPv4 path must stay identical.** M1 proves this two ways:
    - a dry-run diff of every `ip`, `tc` and daemon command line for
      family 4, before and after the change;
    - the Stage32 selection cells, re-run on IPv4 with their certified
      verdicts holding.
  - This changes the certified harness, so it is its own reviewed PR
    (M1).
- 1b: a separate Stage72 tool that copies the parts of `chaos.py` it
  needs. This leaves the harness untouched, but the cells would be
  copies rather than the certified workloads, so the comparison would
  be weaker.

**S72-D2 — Scope of the IPv6 runs.**
- **2a (recommended):**
  - the Stage32 network matrix over IPv6, 46 cells × 3 runs, as
    Stage69 (S3-P2 out, by Stage34);
  - S8 and S9 over IPv6, 3 runs each;
  - the 13 Stage44 scenarios, 3 rounds, on the same build.
- 2b: a selection only: S1–S4 at P0, P2, P3 and P5, plus S7, S8 and
  S9, about 30 cells. This is faster, but it is not the whole matrix.
- T1/T2 (the time campaign) stay out: they test clocks, not the address
  family.

**S72-D3 — Path MTU cells (new, informational).**
- **3a (recommended):** two new cells, each 3 runs for S1 (encrypted
  TCP) and S2 (QUIC), with a 32 MiB transfer and the P0 bound:
  - **M-1280:** the router's links set to MTU 1280 (the IPv6
    minimum), with PTB allowed. *Expected:* both transports complete.
    TCP learns the path MTU from PTB, and QUIC's 1,200-byte packets
    fit.
  - **M-BH:** the same, but PTB dropped in `r` (an `nft` rule). This
    is a PMTU black hole. *Expected:* QUIC completes, because its
    packets fit and its MTU discovery gives up on probes that are
    lost. Encrypted TCP is expected to stall: Linux's
    `tcp_mtu_probing` is 0, the namespace default.

  These cells have no certified verdict, so they are reported as
  outcomes, not as PASS or FAIL. A stall is recorded as a limit for the
  owner, not fixed in Stage72.
- 3b: no MTU cells.

**S72-D4 — Verdict rule for the IPv6 matrix.**
- **4a (recommended):** each IPv6 cell is compared with the same
  cell's certified IPv4 verdict. It is judged under the same rule,
  including the owner rules: F2, F3, the P3 limit as accepted in
  Stage69, and the kernel-tail rule.
  - Any other outcome is a **finding**. It is recorded raw, with no
    rerun or reclassification (Stage38), and the sweep runs to the end.
  - A crash, a hash mismatch, a plain-TCP downgrade or a fence that
    does not hold stops the sweep at once, as in S69-D4a.
  - Each finding the owner wants addressed gets its own stage.
- 4b: IPv6 gets its own verdicts, set after the runs. Rejected: that
  decides after seeing the data.

**S72-D5 — Build.**
- **5a (recommended):** one release build of `main` at the commit where
  M1 merges, used for every M2 run. Its hashes are recorded. M1 changes
  only the harness, so the daemon binary is the Stage69 one if no code
  has merged since.

**S72-D6 — Milestones**, on `main` only, each by its own PR:
- **M1, harness:** the family option (1a), the IPv6 UDP classifier, the
  MTU cells (3a), and a smoke run.
  - The smoke run is one round of S1-P0, S2-P0 and S7-P2 on IPv6. It
    checks that the addresses are IPv6, using `ss`, and that every
    UDP-only qdisc counted drops on IPv6 traffic.
  - The IPv4 dry-run diff and the IPv4 selection cells are also part of
    M1.
- **M2, sweep:** the D2 runs, with the record
  `docs/STAGE72_IPV6_IMPAIRED.md`. It covers:
  - each cell against its IPv4 verdict;
  - timings next to Stage69's;
  - the MTU outcomes.

  Evidence stays under `target/`. Nothing is written to the repository
  while a run is active.
- **M3, closure:** `STATUS`, `INDEX`, `CHANGELOG` and
  `KNOWN_LIMITATIONS`. "IPv6 with the Stage32 impairments" moves out of
  *Not run*, and any accepted limit is added.

## Risks

- **Harness change.** `chaos.py` is the certified harness. 1a keeps the
  IPv4 commands identical and proves it. If the diff is not empty, M1
  stops.
- **Silent no-op impairments.** The IPv4-only classifier is exactly the
  kind of fault that would make IPv6 cells pass for the wrong reason.
  The M1 smoke run checks drop counters, as Stage71 did.
- **ICMPv6 and neighbour discovery** run on the impaired links too. On
  IPv4, ARP is likewise impaired, so the comparison is fair. A P3 or
  P9 cell that fails only because neighbour discovery lost its
  neighbour would still be a finding, with that cause recorded.
- **Run time.** This is about 6 hours for the matrix plus about an
  hour for the rest, the same order as Stage69.
- **Still not covered:**
  - a real IPv6 network: router advertisements and SLAAC, real paths,
    and a WAN, which is not authorised;
  - link-local peers, which the Target Policy refuses;
  - NAT64/DNS64.

## Outside this stage

- rc.4 stays held for the Quinn check on 2027-01-24. Stage72 produces
  evidence an rc.4 audit could cite, and nothing more.
- There are no code changes. Any finding that needs one gets its own
  owner-reviewed stage.
