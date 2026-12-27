# Stage73 M1 — IPv6 TCP MSS clamp

**Merged 2026-12-27 (#231).** The owner kept the dual-stack `[::]` listener unclamped. See the [Stage73 closure](STAGE73_CLOSURE.md).

**Original status (2026-12-27): for owner review.** This is the M1 implementation
of the [Stage73 survey](STAGE73_TCP_PMTU_SURVEY.md). The owner accepted
decisions S73-D0a–D6 on 2026-12-27 (#230). The change is on `main`
only, not in rc.3. M2 verifies it against the D5 expectations.

## Change

`crates/werewolfd/src/transport/dial.rs`:

- `IPV6_TCP_MSS = 1220`. This is 1280 (the IPv6 minimum MTU) less the
  IPv6 and TCP headers (S73-D3a).
- **Dial (S73-D2a).** `connect_tcp` races `connect_one` instead of
  `TcpStream::connect`.
  - An IPv4 address is still `TcpStream::connect`, unchanged.
  - An IPv6 address opens a `TcpSocket::new_v6`, sets `TCP_MAXSEG` to
    1220, then connects. The SYN carries the clamp, so it must be set
    before `connect`.
  - Every peer-facing dial goes through this function:
    - encrypted-TCP sessions and routed hops (`open_tcp`);
    - discovery and governance sync over TCP (`connect_authenticated_tcp`
      → `open_tcp`);
    - the plain-TCP forwarder.
- **Listener (S73-D2a).** `clamp_listener` sets the same MSS on the
  encrypted-TCP session listener right after `bind` (`tcp_encrypted.rs`).
  - Accepted sockets inherit it, and each SYN-ACK advertises it, so a
    peer that does not clamp, such as rc.3, is covered.
  - If `clamp_listener` fails, the listener start fails, just as a
    failed `bind` does.

Target connections, local Fang listeners and QUIC are not changed.
There is no wire-format, handshake, crypto or trust change (S73-D4).

### For the owner: the dual-stack listener

`clamp_listener` does **not** clamp a listener bound to `[::]` without
`IPV6_V6ONLY` (Linux's default). Such a socket also accepts IPv4 clients
as IPv4-mapped addresses. The clamp is per socket, and on a listener it
is fixed before any client arrives. Clamping it would therefore lower
the MSS for IPv4 clients too, against S73-D3a ("IPv4 unchanged").

The consequence: on a `[::]` receiver, only peers whose own dial clamps
are covered. That means `main` from M1 onwards, but not rc.3 peers. A
receiver bound to a specific IPv6 address, or to `[::]` with
`IPV6_V6ONLY`, is clamped. The survey did not foresee this case. The
alternative is to clamp `[::]` as well and accept 1220 for IPv4 clients
of that listener; it is a one-line change if the owner prefers it.

## Tests

`crates/werewolfd/src/transport/dial/tests.rs`, on loopback (MTU 65536,
so an unclamped MSS is about 65,000):

| Test | Asserts |
|---|---|
| `ipv6_dial_clamps_the_mss_on_both_ends` | `connect_tcp` to `[::1]`: dialled and accepted MSS ≤ 1220 |
| `ipv4_dial_is_not_clamped` | `connect_tcp` to `127.0.0.1`: both MSS > 1220 |
| `clamped_ipv6_listener_covers_an_unclamped_dialler` | `[::1]` listener with `clamp_listener`, plain `TcpStream::connect`: both ≤ 1220 |
| `ipv4_and_dual_stack_listeners_are_not_clamped` | `clamp_listener` on `127.0.0.1` and on dual-stack `[::]`, IPv4 client: both > 1220 |

The IPv6 tests skip with a message if the host has no IPv6 loopback.
Here they ran; none was skipped.

## Harness

`tests/integration/stage72_mtu.py`:

- **A plain-TCP leg (`PLAIN`, `tcp-plain`, S73-D5).** A plain-TCP Fang
  dials its target directly, so its echo is `chaos_echo.py` run on B's
  IPv6 link address. The tool starts it itself, with an IPv6 server
  class. `chaos.py` and `chaos_echo.py` are unchanged.
- **`--bins DIR`.** This runs prebuilt binaries, recording their
  hashes, so that M2 can run the "before" side. The Stage69 binaries
  (`werewolfd` `fbc7d174…1673`, `werewolfctl` `79a63263…d2f2`) were
  copied to `target/stage73/before/` before the M1 build overwrote the
  certification target.

## Checks

| Check | Result |
|---|---|
| `cargo fmt --check`, `cargo clippy --all-targets -D warnings` | clean |
| `cargo test --workspace` | 541 passed (537 + 4 new), 0 failed |
| `ci-local.sh` full | PASS 15/15 (`target/ci-local/20261227T122056Z`) |
| Tool smoke, M-1280 from this tree (`werewolfd` `b3193a58…6806`, uncommitted tree) | S1, S2 and PLAIN 3/3 complete, hashes match; `tcp-plain` recorded |
| Tool smoke, M-1280 with `--bins target/stage73/before` | the same; `fbc7d174…` recorded |

The smokes check the tool only. Their data is not M2 evidence (Stage38).
Logs are in `target/stage73/logs/m1-*.log`.

## M2

M2 runs the D5 set:

- M-BH and M-1280, before (`--bins target/stage73/before`) and after;
- the `ss -ti` MSS check on both families;
- IPv6 S1, S3 and S4;
- IPv4 selection cells;
- S8 and S9 on both families;
- `ci-local` and `cargo audit`.

It uses one release build of `main` at the commit where M1 merges.
