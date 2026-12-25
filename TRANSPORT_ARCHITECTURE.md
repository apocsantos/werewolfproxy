# WerewolfProxy Transport Architecture

The normative rules are frozen in the [v1 wire contract](docs/V1_WIRE_CONTRACT.md)
and [v1 CLI contract](docs/V1_CLI_CONTRACT.md). This page is an overview; where
it differs from those contracts, the contracts win.

## Transports

`werewolfd` implements three Fang transports (`crates/werewolfd/src/transport/`):

| Transport | Module | Wire generation | Security |
|---|---|---|---|
| QUIC | `quic.rs` | fang-quic-v3 | TLS 1.3, exact-SPKI Pelt binding, OPEN bound to TLS exporter |
| Encrypted TCP | `tcp_encrypted.rs` | fang-tcp-v3 | TLS 1.3, exact-SPKI Pelt binding, challenge + X25519, AEAD frames |
| Plain TCP | `tcp_plain.rs` | none | Unauthenticated and unencrypted; explicit opt-in only |

A Fang profile picks one transport with
`fang create ... --transport quic|tcp|tcp-plain`. That argument selects the
transport for that profile. On `main` (Stage67, not in rc.3) it may also be
the list `quic,tcp` or `tcp,quic`; see below. Plain TCP is never in a list,
and any other value is refused with `FANG_BAD_TRANSPORT`.

## Selection and fallback

The local automatic selector defaults to `secure` (an alias for `strict`):

```text
QUIC secure → encrypted TCP secure → fail
```

It never silently selects plain TCP. `compatibility` uses the same secure order
unless the invocation explicitly passes `allow-plain-fallback`. `LEGACY`
deliberately keeps the historical weaker fallback behavior. These are local
choices, never a remote capability or downgrade negotiation.

**Fang transport lists (Stage67, `main` only).** A Fang to a direct peer,
or each direct provider of a service, with a list gets its preferred path
and the other encrypted transport as an alternative, from the same
`quic://` address. Each local connection runs inside the Stage27 selection:
preferred, then alternative, then the next provider, abandoning an attempt
only before its ACK verifies. A `dial` failure of the preferred transport
opens a skip window (30 s, doubling to 5 min); when it ends, one probe
connection tries the preferred transport and, on success, new connections
return to it. A `handshake` failure does not switch transport. `fang list`
shows `transport_selection` per provider. Routed hops keep their fixed
transport. See the [closure](docs/STAGE67_CLOSURE.md).

**Transport race (Stage68, `main` only).** When a list connection tries
the preferred transport, it races the transport phase of both: QUIC's
dial, or encrypted TCP's connect and pinned TLS. The alternative starts
250 ms after the preferred one (at once if the preferred fails with no
connection), and the first to finish wins. Nothing naming a target is
sent in that phase; OPEN goes only on the winner, and the loser is closed.
A preferred leg that loses while dialling finishes in the background (one
per provider) and its result feeds the skip window. A `handshake` refusal
on either leg cancels the other. `transport_selection` adds `races` and
`race_wins`. See the [closure](docs/STAGE68_CLOSURE.md).

## Endpoints

Each Pack entry has exactly one address, and Pack validation rejects two
entries with the same fingerprint or public key, so one identity cannot be
added twice as transport-specific aliases.

A Fang requesting `tcp` or `tcp-plain` reuses the peer's address with the
scheme rewritten to `tcp://` and the same host and port (`policy.rs`). A
receiver reachable over both transports from one Pack entry therefore listens
on the same port number for TCP and UDP, for example
`--listen 0.0.0.0:9560 --quic-listen 0.0.0.0:9560`. When the listeners use
different ports, switching transport means changing the address with
`pack set-address`, as in the Stage22R tests.

Changing a Pack member's address invalidates its active Fangs; they are not
live-refreshed onto the new endpoint (Stage22R LC-01).

## Routed sessions and providers

A Pack member can be reached through one relay, set with `route set PEER
--via RELAY [--hop quic|tcp]` (Stage26). The Fang opens an ordinary session
to the relay over the route's hop, whose target is the destination's
encrypted-TCP listener, and runs the unchanged encrypted-TCP session to
the destination inside it:

```text
A ──[outer: QUIC or encrypted TCP, A↔B keys]── B ──[plain TCP]── D:8443
   └──────────[inner: encrypted TCP, TLS pinned to D, A↔D keys]──────────┘
```

No message is added: the relay authorizes the destination's listener with
its own Target Policy, and the destination authorizes the requester end to
end. The inner session is always encrypted TCP; the hop chooses the outer
transport, so `--transport` selects nothing for a routed peer and
`tcp-plain` is refused. A failure at either hop resets the local
connection. Exactly one relay: a relay cannot itself be routed and a
routed peer cannot relay. The relay learns the requester's identity, the
destination's listener address and the session's timing and volume, not
the service, the target or the payload.

A service with several providers (Stage27) tries them in order for each
local connection, each through its own direct or routed session, and moves
to the next only while the current one has not yet been established
(unreachable, TLS pin mismatch, OPEN refused); after a verified ACK, a
failure resets the connection. One connection has 15 s to find a provider.

## Setup under loss and reordering

Stage32 found and fixed two setup failures, both on the initiator and
neither changing a message:

- **Encrypted TCP** retries its setup once, on a new connection, if it
  fails before the first byte of the receiver's challenge (F1). The
  receiver's 5 s setup window is unchanged. Encrypted-TCP sockets also set
  `TCP_NODELAY` (F4), so small handshake writes are not held back.
- **QUIC** opens its stream only after the receiver has confirmed the
  handshake (HANDSHAKE_DONE). Before that, the receiver discards 1-RTT
  packets, and a reordered OPEN could be lost (F5). This costs about one
  round trip per session setup.

## Idle sessions and liveness

Transport liveness keeps an idle session alive while the path and peer
respond, subject to the local admission rules below:

- **QUIC:** the initiator sends a keep-alive PING after 10 s of silence
  (`quic_fang.rs`). The 30 s idle timeout still applies, so a dead path
  ends the session about 30 s after the last packet was received.
- **Encrypted TCP:** there is no application idle timeout. Both ends enable
  kernel TCP keep-alive (first probe after 30 s idle, then every 10 s,
  3 probes) and a 60 s `TCP_USER_TIMEOUT` for unacknowledged data
  (`tcp_encrypted.rs`).

This supersedes the earlier behaviour, where idle sessions were closed after
about 30 s on QUIC (Stage16: no keep-alive) and 60 s on encrypted TCP (a
per-frame read timeout), which broke idle interactive sessions such as SSH.
Keep-alive PINGs and TCP probes are additional observable traffic; they do
not change any frame format or handshake.

On development `main` after rc.2, Stage43's local/source pressure rule
can reset an idle client after 60 s without payload activity. Stage54 also
permits one useful committed own-Fang replacement on authenticated peer-share
pressure, even below 64 local slots. Transport keep-alives do not count as
payload activity. There is no automatic expiry at 60 s; a newcomer must
encounter applicable pressure. One victim is shared across local, source
and peer triggers; cleanup/capacity races can still deny admission.
See the [Stage54 closure](docs/STAGE54_CLOSURE.md) and
[current limitations](KNOWN_LIMITATIONS.md). Frozen archives are unchanged.

Stage32 certified these limits under impairment: a session whose data
stays unacknowledged for 60 s (encrypted TCP) or that hears nothing for
30 s (QUIC) ends, including when a peer process is stopped that long, and
QUIC reads reordering as loss, so its throughput under jitter is about a
third of encrypted TCP's. A QUIC stream carries at most 64 KiB per round
trip, the cost of its receive-window memory bound. See
[Known limitations](KNOWN_LIMITATIONS.md).

## Abnormal session end

A Fang closes the local application's socket, and the receiver closes its
target socket, with a TCP reset (RST) when a session ends abnormally: a
transport error, a dead path, cancellation, revocation or Silver. Only a
clean end of both directions closes with FIN. An application therefore sees
a failed transfer as an error, not as an EOF that looks like completion.

Between the wolves, QUIC signals an abnormal end with a stream reset in both
directions: the receiver resets when the target fails after the ACK, and the
initiator resets on a local error or cancellation (never Quinn's implicit FIN
on drop). On a clean end the initiator closes the connection only after the
receiver has acknowledged the whole upload, and the receiver lets its stream
tasks finish writing received data to the target after that normal close
(bounded by the idle timeout). On encrypted TCP a direction ends cleanly only
after TLS `close_notify` at a frame boundary; a TCP close without it, a reset
or a cut inside a frame is reported as a reset. When the target finishes
first, an encrypted TCP session ends as a whole (releasing authority at
once), so an upload not yet finished is reported to the target as a reset;
QUIC instead keeps the upload direction open. See the
[session-end signalling proposal](docs/SESSION_END_SIGNALLING_PROPOSAL.md).

## Responsibilities

Each transport covers the same lifecycle:

1. open the local listener
2. connect to the peer
3. authenticate the receiver (TLS 1.3 + Pelt SPKI) and the sender (signed OPEN)
4. request an authorized remote target
5. pipe bytes in both directions, including half-close
6. close gracefully on cancellation

## Not yet implemented

The code currently dispatches on a `FangTransport { Tcp, Quic }` enum and a
`plain_tcp` flag (`transport/mod.rs`). Planned but not built:

- a shared `FangTransport` trait with uniform
  `connect` / `open` / `pipe` / `health` / `shutdown` operations
- transport health scoring (availability, recent failures, latency,
  throughput, reconnect count, last success, last error); Stage67 keeps
  only per-provider skip-window state and session counts
- background recovery checks independent of traffic (Stage67's return to
  the preferred transport probes with a real connection, and only for
  direct peers with a transport list)

## Validation

- Stage9–20 security and soak certification, frozen in the
  [Stage21 RC1 audit](docs/STAGE21_RC1_AUDIT_FREEZE.md).
- Stage22/22R real-WAN validation of QUIC and encrypted TCP: sustained
  full-duplex integrity, receiver/initiator restart, hard crash and hard path
  loss. See the [documentation index](docs/INDEX.md).
- Stage26 and Stage27 lab gates and real-WAN checks of routed sessions and
  provider failover.
- Stage32 sandbox certification under netem loss, jitter, reordering,
  duplication, corruption and rate limits, on both transports, direct and
  routed ([spec and record](docs/STAGE32_ROBUSTNESS_SPEC.md)).
- Stage67 sandbox cell S8 (UDP blackhole, fallback to encrypted TCP and
  return to QUIC) and the Stage32 selection cells
  ([M3](docs/STAGE67_M3_REGRESSION.md)).
- Stage68 cells S8 (rerun: every blackholed session under 1 s) and S9 (UDP
  delayed 400 ms: TCP wins the race with no skip window, QUIC returns when
  the delay ends), with the Stage32 selection cells
  ([M3](docs/STAGE68_M3_REGRESSION.md)).
