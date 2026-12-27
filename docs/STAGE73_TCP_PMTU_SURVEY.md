# Stage73 survey — TCP over IPv6 path-MTU black holes

**Decisions accepted (2026-12-27):** the owner merged this survey (#230) and approved S73-D0a–D6. [M1](STAGE73_M1_CLAMP.md) records the implementation, [M2](STAGE73_TCP_PMTU.md) the verification, and the [closure](STAGE73_CLOSURE.md) the outcome (CLOSED 2026-12-27).

**Original status (2026-12-27): for owner review. Docs only.** This PR proposes no
code, harness, protocol, dependency or verdict change.

## Problem

Stage72's M-BH cell ([M2](STAGE72_IPV6_IMPAIRED.md#path-mtu-cells-informational))
has three parts:
- an IPv6 path with a 1,280-byte link;
- a sender whose MSS assumes a 1,500-byte path (1,440 bytes);
- a router whose ICMPv6 Packet Too Big (PTB) messages are dropped.

In that cell, an encrypted-TCP Fang carried no data in any of three
runs, and the 60 s liveness policy (F2) reset it. QUIC completed. This
is recorded in `KNOWN_LIMITATIONS` ("IPv6 on `main` after Stage72").

PMTU black holes are common on real networks: tunnels, PPPoE, VPNs and
firewalls that drop ICMPv6. IPv6 routers never fragment, so a sender
that does not learn the path MTU cannot get its full-size segments
through. The handshake still works, because its packets are small. The
session then stalls on the first full-size data. This affects:
- encrypted-TCP and plain-TCP Fangs;
- routed TCP hops;
- discovery and sync over TCP;
- the TCP leg of a `quic,tcp` list. The list helps only when UDP is
  blocked as well.

## What exists

- **Every peer-facing TCP dial** goes through `dial::connect_tcp`
  (`crates/werewolfd/src/transport/dial.rs`). It races
  `TcpStream::connect` over each resolved address (S46-D4). It serves:
  - the encrypted-TCP session to a peer and each routed hop
    (`tcp_encrypted.rs`, `connect_tcp_session`);
  - the plain-TCP forwarder (`tcp_plain.rs`).
- **The encrypted-TCP session listener** is `TcpListener::bind` in
  `tcp_encrypted.rs`. After accepting, it runs `configure_session_socket`
  (`TCP_NODELAY`, then keep-alive and `TCP_USER_TIMEOUT` 60 s).
- No socket sets an MSS. `socket2` 0.6 (`all` features) is already a
  dependency and exposes `set_mss` (`TCP_MAXSEG`).
- Out of scope here:
  - Target connections (`tcp_encrypted.rs`, `quic.rs`) leave the
    daemon towards the operator's own target.
  - Local Fang listeners are on the operator's host.
- Host: Linux 6.12. `net.ipv4.tcp_mtu_probing` is 0 (the kernel
  default), and it applies to IPv6 TCP too. `tcp_base_mss` is 1024.

### Feasibility probe (2026-12-27)

`target/stage73/probe.py`, outside Git, ran on the M-BH network from
`stage72_mtu.py` with no daemon. A dials B, and B sends 4 MiB to A, so
B's segments meet the narrow link with PTB dropped. A has a 30 s
receive timeout.

| Case | Received | Time | PTB dropped |
|---|---|---|---|
| Nothing set | 0 B (timeout) | 30.0 s | 10 |
| `TCP_MAXSEG` 1220 on A's socket, before `connect` | 4 MiB | 0.005 s | 0 |
| `TCP_MAXSEG` 1220 on B's listening socket, after `bind` | 4 MiB | 0.003 s | 0 |
| `tcp_mtu_probing` 1 in both namespaces, nothing set | 4 MiB | 6.5 s | 9 |

- **The clamp works from either end alone.**
  - The MSS a socket advertises in its SYN or SYN-ACK limits what the
    other end sends.
  - The clamp also limits what the socket itself sends, so one clamped
    end covers both directions.
  - An accepted socket inherits the listener's setting, so it can be
    set after `bind`.
  - On a dial, it must be set before `connect`: the SYN carries it.
- 1220 is 1280 − 40 (IPv6 header) − 20 (TCP header). It fits every IPv6
  path, since the IPv6 minimum MTU is 1,280, unless extension headers
  are added on the way. The kernel takes TCP options out of each
  segment, so the effective MSS was 1208 with timestamps.
- `tcp_mtu_probing` 1 recovered after about 6.5 s. It is a
  per-namespace sysctl, so it is the operator's setting, not the
  daemon's. It was writable inside the unprivileged sandbox namespace.
  On a real host it needs root.

## Decisions

**S73-D0 — Do Stage73.**
- **0a (recommended):** yes, as M1–M3 below.
- 0b: no. Keep the documented limit.

**S73-D1 — Mechanism.**
- **1a (recommended):** the daemon sets `TCP_MAXSEG` on its own
  peer-facing TCP sockets for IPv6, and the docs also describe
  `tcp_mtu_probing` for operators.
  - The clamp needs no peer cooperation and no configuration, and takes
    effect at once.
  - The sysctl also covers IPv4 tunnels, which the clamp (D3) does not.
- 1b: documentation only, recommending `net.ipv4.tcp_mtu_probing=1`.
  There is no code change, but operators must act, and each stall
  still costs several seconds.
- 1c: a smaller MSS chosen per path from measured PMTU. Rejected: the
  kernel already does this when PTB arrives, and the problem is
  precisely that PTB does not arrive.

**S73-D2 — Which sockets.**
- **2a (recommended):**
  - the sockets `dial::connect_tcp` opens, set before `connect`. These
    cover encrypted-TCP sessions, routed hops, discovery and sync over
    TCP, and the plain-TCP forwarder. For plain TCP, the remote end is
    not a Werewolf daemon, and the clamp still works from one end.
  - the encrypted-TCP session listener, set after `bind`. This covers
    peers that dial in without the clamp, such as rc.3.
- 2b: the dial only. Smaller, but an older peer dialling a new
  receiver stays exposed.
- Target connections and local Fang listeners are not changed in either
  option.

**S73-D3 — Value and families.**
- **3a (recommended):**
  - IPv6: a fixed 1220 when the socket's family is IPv6. This is
    derived from the protocol minimum, so there is no configuration
    knob.
  - IPv4: unchanged. IPv4 has no comparable floor short of 536, which
    would cost a lot on every path. IPv4 black holes are left to
    `tcp_mtu_probing` (D1), and are documented.
  - Cost on IPv6: about 18 % more segments than at 1440. Payload
    efficiency per packet goes from 96.0 % to 95.3 %. On real links the
    difference is small; it is recorded in M2, not asserted.
- 3b: a configurable `tcp_mss` (default 1220 on IPv6) to allow larger
  segments on known-good paths. This adds a configuration surface for
  a small gain. It can be added later.
- 3c: clamp IPv4 too, for example to 1360. Rejected for now: it is an
  arbitrary value that fixes some tunnels and not others.

**S73-D4 — What is not changed.** There is no wire-format, handshake,
crypto or trust change, and no peer needs to upgrade: segment size is
negotiated per connection by TCP itself. It is still a dial-path
change, so it follows the owner-review rule for M1. It lands on `main`
only, not in rc.3. An rc.4 audit would include it.

**S73-D5 — Verification (M2), with every expectation set here, before
any run.**
- **Stage72 M-BH cell:**
  - S1 must complete 3 of 3 with matching hashes, in the P0 range
    (about 1.2 s).
  - S2 is unchanged: it completes.
  - A plain-TCP leg is added to `stage72_mtu.py` (3 runs): before the
    change, it is expected to stall as S1 did; after, to complete.
  - The before run uses the Stage69 binary `fbc7d174…1673`, so the
    comparison is A/B on the same harness.
- **Stage72 M-1280 cell:** both transports complete. PTB is not needed
  for TCP (0 expected).
- **An `ss -ti` check:**
  - in a family 6 run, the encrypted-TCP sessions on both daemons show
    `mss` at most 1220;
  - in a family 4 run, they show the unchanged value (1448).
- **IPv6 TCP regression:** S1 (P0–P9), S3 (TCP and QUIC hops, P3–P5 by
  their rules) and S4 over IPv6, 3 runs each. Each is judged against
  its certified verdict under the S72-D4a rules, findings recorded raw
  (Stage38).
- **IPv4 identity:** the Stage32 selection cells (9) on IPv4, and S8
  and S9 on both families. A unit test asserts that `TCP_MAXSEG` is
  not set on IPv4 sockets.
- `ci-local.sh` full and `cargo audit`.

**S73-D6 — Milestones**, on `main` only, each its own PR:
- **M1, implementation:** the clamp in `dial::connect_tcp` and the
  session listener, unit tests for both families, and the `stage72_mtu.py`
  plain-TCP leg. For owner review.
- **M2, verification:** the D5 runs and the record
  `docs/STAGE73_TCP_PMTU.md`.
- **M3, closure:** `STATUS`, `INDEX`, `CHANGELOG`, `KNOWN_LIMITATIONS`
  (the Stage72 entry rewritten; `tcp_mtu_probing` advice for IPv4) and
  the operator docs.

## Risks

- **Dial-path change.** `dial::connect_tcp` sits under every TCP
  session. Its race (Stage46) and the Stage67/68 lists must behave as
  before. Building the socket with `TcpSocket` before `connect` changes
  how it is created, so M1 keeps the same flags. Tokio's
  `TcpStream::connect` sets none beyond non-blocking and close-on-exec.
- **Listener construction.** The clamp is set on the existing listener
  after `bind`, so `bind` itself is unchanged.
- **Extension headers or tunnels below 1,280.** IPv6 does not allow
  links below 1,280. A path that adds headers after the sender could
  still need PTB. This is rare and outside this stage.
- **Throughput.** A small per-packet cost on IPv6. A path that could
  carry larger segments no longer uses them.

## Outside this stage

- QUIC is unchanged. Its 1,200-byte base already fits.
- No real IPv6 network or WAN.
- rc.4 stays held for the Quinn check on 2027-01-24.
