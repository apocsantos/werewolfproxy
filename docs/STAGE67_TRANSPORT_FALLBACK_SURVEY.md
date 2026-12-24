# Stage67 — Transport fallback and return survey

**Decisions accepted (2026-12-24):** the owner merged this survey (PR
#211) and approved every recommendation: **0a, 1a, 2a, 3a, 4a, 5a, 6a,
7a**. [M1](STAGE67_M1_REPRODUCTION.md) confirmed the gap. The text below
is the proposal as reviewed.

**Original status (2026-12-24): for owner review. Docs only.** No code, protocol,
configuration or certification change has been made. Decisions
**S67-D0–D7** below need the owner. The frozen `v1.0.0-rc.1`, `rc.2` and
`rc.3` tags and archives are unaffected.

## 1. Where we are

[STATUS](STATUS.md#known-gaps) and the
[transport architecture](../TRANSPORT_ARCHITECTURE.md#not-yet-implemented)
list three unbuilt items: a shared `FangTransport` trait, transport
health scoring, and automatic return to the preferred transport. Today:

- **A Fang has one transport, fixed when it opens.** `fang.open` takes
  `transport` (`quic` by default, `tcp`, or `tcp-plain`), and
  `policy::select_peer_transport` turns the peer's Pack address into
  that transport. For `tcp`, a `quic://host:port` address is rewritten to
  `tcp://host:port`.
- **Stage27 provider failover** (`transport/failover.rs`) is the only
  failover in the daemon. Each local connection tries the operator's
  providers in order, all with the **same** requested transport. It moves
  on only before the provider's ACK verifies (decision 2a), with at most 4
  providers within the 15 s `CLIENT_WINDOW` (4a). It never changes the
  transport: "direct providers use the requested transport and never swap
  a Pack address scheme".
- **Stage45 `FangHealth`** (`transport/fang_health.rs`) counts failed
  setups per Fang. It classifies each as `dial` (no connection was made),
  `handshake` (reached but not established) or `target`, logs it at a
  bounded rate, and shows `sessions_failed`/`last_failure` in `fang list`.
  It does no scoring and changes no behaviour.
- **The only automatic QUIC/TCP choice is a client-side script**:
  `scripts/wolf-b.sh auto --policy secure|strict|compatibility|legacy`,
  which Stage32 S7 exercises. It picks among Fangs the operator has
  already opened, one per transport, and the application has to use the
  URL it returns.

**The practical gap.** If UDP is blocked or degraded on a path, every
connection to a QUIC Fang fails. With no answer, each one costs the 5 s
handshake deadline (Stage27 gate). The operator has to notice, open a
`tcp` Fang on another port and repoint the application. When UDP comes
back, nothing moves traffic back to QUIC.

## 2. Goals and non-goals

**Goals:**
- A Fang can use QUIC and fall back to encrypted TCP for new connections,
  then return to QUIC when it works again, with no operator action and no
  local port change.
- The decision is visible to the operator.

**Non-goals:**
- No change to the wire protocol, handshake, OPEN, receiver or target
  authorization.
- No plain TCP fallback, ever.
- No migration of a live session between transports.
- No load balancing, latency or throughput scoring.
- No change to routed hops (a route fixes its hop transport, Stage26).

## 3. Decisions

### S67-D0 — Do this stage at all

- **0a (recommended):** yes, with the scope below.
- **0b:** no. Keep the script selector and record the gap as permanent.

### S67-D1 — Mechanism

- **1a (recommended): per-connection alternatives.** Extend the Stage27
  loop so that each provider can have an ordered list of transports, for
  example `--transport quic,tcp`. For each local connection: provider 1
  over QUIC, then provider 1 over encrypted TCP, then provider 2, and so
  on. The abandonment boundary stays exactly 2a: only before the ACK
  verifies, never after, so no application byte is replayed. It reuses
  audited code and needs no background traffic.
- **1b: Fang-level switch.** A background task watches health and
  switches the whole Fang between transports, with separate recovery
  probes. Larger, and it adds idle traffic (see D3).
- **1c:** none in the daemon (same as 0b).

### S67-D2 — Which fallbacks are allowed

- **2a (recommended):** only between the two authenticated transports,
  QUIC and encrypted TCP. It is opt-in per Fang, and the default (a single
  transport) is unchanged. `tcp-plain` can never appear in a list, and a
  list containing it is refused at open.
- **2b:** also allow `tcp-plain` as a last resort. **Not recommended**:
  that would be an unauthenticated downgrade.

### S67-D3 — Return to the preferred transport

With 1a, every connection tries the preferred transport first, so return
is automatic. The cost is the 5 s deadline on every connection while UDP
is blocked.

- **3a (recommended): a skip window after a `dial`-class failure only.**
  After the preferred transport fails with `dial` (no connection was
  made, Stage45's class), new connections skip it for a window: 30 s,
  doubling on each repeat up to 5 min, and reset by any success. When the
  window ends, the next real connection tries the preferred transport
  again; that connection is the probe. A `handshake`-class failure does
  **not** open the window or move to the next transport. Reaching the peer
  and being refused would happen the same way on TCP, and retrying it
  across transports would only look like probing.
- **3b: background probes.** A periodic dial (and handshake) to the peer
  while the window is open. It finds recovery sooner, but it sends
  traffic when the Fang is idle, and every probe is an authenticated
  connection the receiver must handle and count against quotas.
- **3c: no memory.** Simplest, but each connection pays 5 s while UDP is
  blocked.
- **3d: racing** (start TCP 250 ms after QUIC, keep the first to
  establish). This is the fastest for the user. But the loser can reach an
  established session, with a signed OPEN, an ACK and a share of the
  receiver's quota, that is then dropped. **Not recommended** without a
  protocol review.

### S67-D4 — Health visibility

- **4a (recommended):** extend Stage45 `FangHealth`.
  - `fang list` shows the transport list, sessions per transport, the
    current state (`preferred`, or `fallback until <t>`) and the last
    switch.
  - Each switch and each return is logged at the Stage42 bounded rate.
  - No scores.
- **4b:** the full scoring set (availability, latency, throughput,
  reconnect count). **Not recommended**: no part of the daemon would
  consume it without load balancing.

### S67-D5 — The `FangTransport` trait

- **5a (recommended):** no standalone refactor. Introduce shared code
  only where 1a needs it, so the certified QUIC and encrypted TCP paths
  stay as they are.
- **5b:** refactor to the trait first, then build on it. This would
  re-validate every transport path for no behaviour gain.

### S67-D6 — Scope of the first version

- **6a (recommended):** direct providers only, including Stage27
  fallbacks. A routed provider keeps its route's hop. Bounds: at most 4
  providers × 2 transports = 8 attempts, still inside the unchanged 15 s
  window. The receiver must listen on the same host:port for both
  transports, which the existing `tcp` rewrite already assumes.
- **6b:** routed hops too (Y chooses its hop to B). That changes relay
  behaviour, which Stage26/34/37 certified. Deferred.

### S67-D7 — Delivery and validation

- **7a (recommended):** the usual milestones, on `main` only.
  - **M1:** reproduce the gap in a sandbox (a UDP-blackholed QUIC Fang
    fails every connection) and record the cost per connection.
  - **M2:** implement 1a + 2a + 3a + 4a, with unit tests for the window
    and the classification.
  - **M3:** regression. Add a new lab gate and a new chaos cell (S8: UDP
    blackhole, then heal; every connection completes over TCP while it
    is blocked, and new connections return to QUIC within the window
    after healing; nothing over plain TCP; no replay after the ACK). The
    Stage32 cells must keep their certified verdicts, and ci-local must
    pass 15/15.
  - **M4:** closure.
- Any rc.4 is a separate decision (it currently waits for the 2027-01-24
  Quinn #2976 check).

## 4. Security notes

- **No protocol change.** Both transports already use TLS 1.3 with Pelt
  SPKI pinning, a signed OPEN and the same target authorization. The
  receiver does not change, and the choice is local to the initiator.
- **Forced fallback.** An on-path attacker who blocks UDP can push a Fang
  onto encrypted TCP. That is already possible today, when the operator
  reacts by opening a `tcp` Fang, and TCP is equally authenticated. What
  changes is only the traffic shape on the wire, which the
  [security nonclaims](../KNOWN_LIMITATIONS.md#security-nonclaims) already
  exclude (no traffic-analysis resistance). The switch is logged and shown
  in `fang list`, so a forced fallback is visible. It is never a fallback
  to plain TCP (2a).
- **No replay.** Like Stage27, no attempt starts after the ACK of an
  earlier one verified, so no application byte is sent twice.
- **No extra probing.** Under 3a, `handshake` refusals do not trigger
  another transport, and there is no idle traffic.

Under the crypto-change discipline, implementation starts only after the
owner approves these decisions. Any later change to the wire behaviour
(for example 3d) would need its own review.

## 5. Recommendation

**0a, 1a, 2a, 3a, 4a, 5a, 6a, 7a.** This closes the "automatic return"
gap with the smallest change: one extended selection loop, a skip window
and better health output. It reuses the audited Stage27 boundary,
sends nothing extra on the wire and leaves the certified paths
untouched. Health scoring stays a visibility feature, and the trait
refactor is not pursued for its own sake.
