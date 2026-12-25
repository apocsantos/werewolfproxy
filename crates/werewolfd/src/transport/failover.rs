//! Stage27 provider Fangs (`docs/STAGE27_PROVIDER_SELECTION_DESIGN.md`).
//!
//! A service with fallbacks is served by one local listener whose every
//! connection tries the providers in operator order (decision 3a). Each
//! attempt is the ordinary session to that provider (direct QUIC, direct
//! encrypted TCP, or Stage26 routed), so each provider authorizes the
//! requester itself. A provider is abandoned only before its session is
//! established, that is before its ACK verifies and before any application
//! byte is read from the local socket (decision 2a); a failure after that
//! point resets the local connection, never retried. The whole selection
//! for one connection has `hs::CLIENT_WINDOW` (decision 4a); when every
//! provider fails, or the window ends, the local connection is reset.
//!
//! Stage67 gives a direct provider with a transport list a second path;
//! Stage68 (`race.rs`) races the two paths' transport phases before OPEN,
//! and the session runs on the winner only.

use super::dial::QuicAddress;
use super::fallback::{Outcome, Plan, Preference, PreferredAttempt};
use super::fang_health::FailureClass;
use super::race::{self, Behind, Leg, Raced};
use super::relay::{self, Routed};
use super::tcp_encrypted::{
    connect_tcp_session, connect_tcp_transport, open_tcp_session, secure_copy_client_side,
    SetupRetry, TcpTransport,
};
use crate::{
    handshake as hs,
    policy::{select_peer_transport, transport_list, ExpectedPeerIdentity},
    quic_fang::{connect_v3_on, open_v3_on, proxy_streams, CloseClientConnection},
};
use std::sync::Arc;
use tokio::{
    io::{self, AsyncRead, AsyncWrite},
    sync::oneshot,
    time::{sleep_until, Instant},
};
use werewolf_core::{
    pack::PeerRecord, pelt::PeltIdentity, route::Route, service::ServiceDefinition,
};

/// How one provider is reached, resolved against the Pack when the Fang
/// opens.
#[derive(Clone)]
pub(crate) enum Path {
    /// Open-time readiness answers and the source to refresh on each dial.
    Quic(QuicAddress),
    Tcp(String),
    Routed(Box<Routed>),
}

#[derive(Clone)]
pub(crate) struct Provider {
    pub(crate) peer: String,
    pub(crate) remote: String,
    pub(crate) expected: ExpectedPeerIdentity,
    pub(crate) path: Path,
    /// Stage67: with a transport list, a direct provider's second
    /// transport, and the list's order. `None` for a single transport and
    /// for a routed provider (its route fixes the hop, S67-D6a).
    pub(crate) alternative: Option<(Path, [&'static str; 2])>,
}

impl Provider {
    fn quota_peers(&self) -> Vec<&ExpectedPeerIdentity> {
        let mut peers = vec![&self.expected];
        if let Path::Routed(routed) = &self.path {
            peers.push(&routed.relay);
        }
        peers
    }

    /// The Pack members this provider depends on: itself and its relay.
    pub(crate) fn uses(&self) -> Vec<String> {
        match &self.path {
            Path::Routed(routed) => vec![self.peer.clone(), routed.via.clone()],
            _ => vec![self.peer.clone()],
        }
    }
}

/// Resolves every provider of `service` for `requested` (`quic` or `tcp`;
/// a routed provider's hop comes from its route). Every provider must
/// resolve, or the open fails: the list never silently shrinks. Plain TCP
/// is not used with fallbacks.
pub(crate) fn resolve(
    service: &ServiceDefinition,
    peers: &[PeerRecord],
    routes: &[Route],
    requested: &str,
    resolved: &super::dial::Resolved,
) -> Result<Vec<Provider>, (&'static str, String)> {
    if requested == "tcp-plain" {
        return Err((
            "FANG_INVALID",
            "plain TCP is not used with service fallbacks".into(),
        ));
    }
    service
        .providers()
        .map(|(peer, remote)| {
            let record = peers
                .iter()
                .find(|p| p.name == peer)
                .ok_or_else(|| ("FANG_UNKNOWN_PEER", format!("Unknown peer: {peer}")))?;
            let expected = ExpectedPeerIdentity {
                fingerprint: record.fingerprint.clone(),
                public_key_b64: record.public_key_b64.clone(),
            };
            let mut alternative = None;
            let path = match routes.iter().find(|route| route.peer == peer) {
                Some(route) => Path::Routed(Box::new(relay::resolve(
                    route, record, peers, requested, resolved,
                )?)),
                None => match transport_list(requested) {
                    None => direct_path(peer, requested, &record.address, resolved)?,
                    Some(order) => {
                        let preferred = direct_path(peer, order[0], &record.address, resolved)?;
                        let other = direct_path(peer, order[1], &record.address, resolved)?;
                        alternative = Some((other, order));
                        preferred
                    }
                },
            };
            Ok(Provider {
                peer: peer.to_owned(),
                remote: remote.to_owned(),
                expected,
                path,
                alternative,
            })
        })
        .collect()
}

/// A direct provider's path over one transport.
fn direct_path(
    peer: &str,
    transport: &str,
    address: &str,
    resolved: &super::dial::Resolved,
) -> Result<Path, (&'static str, String)> {
    match select_peer_transport(transport, address) {
        Ok(super::FangTransport::Quic(address)) => {
            let initial = resolved.addresses(&address).map_err(|reason| {
                (
                    "FANG_BAD_QUIC_ADDRESS",
                    format!("{peer}: QUIC address {address} {reason}"),
                )
            })?;
            Ok(Path::Quic(QuicAddress::from_open(&address, initial)))
        }
        Ok(super::FangTransport::Tcp(address)) => Ok(Path::Tcp(address)),
        Err(_) => Err((
            "FANG_BAD_ADDRESS",
            format!("{peer} has no usable {transport} address"),
        )),
    }
}

/// A provider with the QUIC peer (its endpoints) its attempts reuse, as a
/// direct QUIC Fang reuses one per activation.
struct Ready {
    provider: Provider,
    endpoint: Option<crate::quic_fang::QuicPeer>,
    /// Stage67: the alternative path's QUIC peer, and the preference
    /// between the two paths; both `None` without an alternative.
    alternative_endpoint: Option<crate::quic_fang::QuicPeer>,
    preference: Option<Arc<Preference>>,
}

/// A path's completed transport phase (Stage68): nothing naming a target
/// has been sent on it.
enum Transport {
    Quic(quinn::Connection),
    Tcp(Box<TcpTransport>),
}

impl Transport {
    /// Closes a transport that lost the race or outlived its connection.
    fn close(self) {
        if let Self::Quic(connection) = self {
            connection.close(hs::V3_REJECT_CODE.into(), b"");
        }
        // A TCP transport closes when dropped.
    }
}

impl Ready {
    /// Path `which` (0 preferred, 1 alternative) and its QUIC peer.
    fn path(&self, which: usize) -> (&Path, Option<&crate::quic_fang::QuicPeer>) {
        match (which, &self.provider.alternative) {
            (1, Some((path, _))) => (path, self.alternative_endpoint.as_ref()),
            _ => (&self.provider.path, self.endpoint.as_ref()),
        }
    }

    fn label(&self, which: usize) -> String {
        match &self.provider.alternative {
            Some((_, order)) => format!("{} over {}", self.provider.peer, order[which]),
            None => self.provider.peer.clone(),
        }
    }

    fn served(&self, which: usize) {
        if let Some(preference) = self.preference.as_deref() {
            preference.served(which);
        }
    }

    /// Path `which`'s transport phase, owning what it needs so that a lost
    /// preferred dial can go on in the background (S68-D4a).
    fn leg(&self, which: usize) -> Leg<Transport> {
        match self.path(which) {
            (Path::Quic(_), Some(peer)) => {
                let peer = peer.clone();
                Box::pin(async move { peer.dial().await.map(Transport::Quic) })
            }
            (Path::Tcp(address), _) => {
                let address = address.clone();
                let expected = self.provider.expected.clone();
                Box::pin(async move {
                    // As in `attempt`: no second connect to a peer that did
                    // not answer (Stage48 O1).
                    connect_tcp_transport(&address, &expected, SetupRetry::NotAConnectTimeout)
                        .await
                        .map(|transport| Transport::Tcp(Box::new(transport)))
                })
            }
            _ => Box::pin(async { Err(hs::rejected()) }),
        }
    }
}

fn quic_peer_for(
    path: &Path,
    expected: &ExpectedPeerIdentity,
) -> Option<io::Result<crate::quic_fang::QuicPeer>> {
    match path {
        Path::Quic(addresses) => Some(crate::quic_fang::QuicPeer::open(
            expected,
            addresses.clone(),
        )),
        Path::Routed(routed) if routed.hop == werewolf_core::route::RouteHop::Quic => {
            Some(relay::fang_peer(routed))
        }
        _ => None,
    }
}

pub(crate) async fn run_failover_forwarder(
    fang_id: &str,
    local: &str,
    providers: Vec<Provider>,
    identity: PeltIdentity,
    cancellation: crate::fang_registry::FangCancellation,
    ready: oneshot::Sender<io::Result<()>>,
) -> io::Result<()> {
    let admission =
        match cancellation.register_quota(providers.iter().map(Provider::quota_peers).collect()) {
            Ok(admission) => admission,
            Err(error) => {
                let _ = ready.send(Err(error));
                return Ok(());
            }
        };
    let mut prepared = Vec::with_capacity(providers.len());
    for provider in providers {
        let alternative = provider.alternative.as_ref().map(|(path, _)| path);
        let prepared_peers: io::Result<Vec<_>> = std::iter::once(&provider.path)
            .chain(alternative)
            .map(|path| quic_peer_for(path, &provider.expected).transpose())
            .collect();
        let mut peers = match prepared_peers {
            Ok(peers) => peers.into_iter(),
            Err(error) => {
                let _ = ready.send(Err(io::Error::new(error.kind(), error.to_string())));
                return Err(error);
            }
        };
        let endpoint = peers.next().flatten();
        let alternative_endpoint = peers.next().flatten();
        let preference = provider.alternative.as_ref().map(|(_, order)| {
            let preference = Arc::new(Preference::new(
                &format!("{fang_id} to {}", provider.peer),
                *order,
            ));
            cancellation
                .health()
                .add_selection(&provider.peer, preference.clone());
            preference
        });
        prepared.push(Ready {
            provider,
            endpoint,
            alternative_endpoint,
            preference,
        });
    }
    let listener = match super::fang_accept::FangListener::bind(local).await {
        Ok(listener) => {
            let _ = ready.send(Ok(()));
            listener
        }
        Err(error) => {
            let _ = ready.send(Err(io::Error::new(error.kind(), error.to_string())));
            return Err(error);
        }
    };
    cancellation.await_activation().await?;
    let order: Vec<&str> = prepared.iter().map(|p| p.provider.peer.as_str()).collect();
    println!(
        "🦷 {} listening locally on {} → {}",
        fang_id,
        local,
        order.join(", ")
    );
    let prepared = std::sync::Arc::new(prepared);

    let mut acceptor = super::fang_accept::FangAcceptor::new_listener(listener, fang_id);
    loop {
        let (mut inbound, _, slot) = acceptor.accept().await;
        if inbound.arm_reset_on_close().is_err() {
            continue;
        }
        let prepared = prepared.clone();
        let identity = identity.clone();
        let health = cancellation.health();
        let admission = admission.clone();
        cancellation.spawn(async move {
            let served = slot
                .serve(select_and_serve(
                    &mut inbound,
                    &prepared,
                    &identity,
                    &admission,
                ))
                .await;
            match served {
                Some(Served::Clean) => {
                    let _ = inbound.disarm_reset_on_close();
                }
                // No provider established a session (Stage45).
                Some(Served::NoProvider(class, detail)) => health.record(class, &detail),
                Some(Served::Failed) | None => {}
            }
            // Otherwise (failed, or evicted in Stage43) the socket stays
            // armed: the application sees a reset, never a session that
            // looks complete.
        });
    }
}

/// How one local connection's provider selection ended.
#[derive(Debug, PartialEq)]
enum Served {
    /// A provider's session ended cleanly.
    Clean,
    /// A provider's session failed after it was established.
    Failed,
    /// No provider established a session (every one failed, or the window
    /// ended): `handshake` if any provider was reached, otherwise `dial`;
    /// and each provider's error, in order.
    NoProvider(FailureClass, String),
}

/// Tries the providers in order for one local connection. With a
/// transport list (Stage67), each provider's preferred path is tried and
/// then its alternative, unless the skip window sends the connection
/// straight to the alternative.
async fn select_and_serve(
    inbound: &mut (impl AsyncRead + AsyncWrite + Unpin),
    providers: &[Ready],
    identity: &PeltIdentity,
    admission: &super::peer_quota::Membership,
) -> Served {
    let deadline = super::fang_accept::selection_deadline(hs::CLIENT_WINDOW);
    let mut class = FailureClass::Dial;
    let mut errors = Vec::new();
    'providers: for (index, ready) in providers.iter().enumerate() {
        if Instant::now() >= deadline {
            errors.push(format!("{}: selection window ended", ready.provider.peer));
            break;
        }
        let _reservation = match admission.reserve_reclaim(index, deadline).await {
            Ok(reservation) => reservation,
            Err(error) => {
                errors.push(format!("{}: {error}", ready.provider.peer));
                continue;
            }
        };
        let plan = ready
            .preference
            .as_deref()
            .map(|preference| preference.plan(Instant::now()));
        let mut paths = Vec::with_capacity(2);
        if plan != Some(Plan::Skip) {
            paths.push(0);
        }
        if ready.provider.alternative.is_some() {
            paths.push(1);
        }
        if let (true, Some(plan)) = (paths == [0, 1], plan) {
            // Stage68: both paths would be tried, so race their transport
            // phases instead of waiting for the preferred one to fail.
            match raced_attempt(inbound, ready, plan, identity, deadline, &mut errors).await {
                Step::Done(served) => return served,
                Step::Next(failed) => {
                    if failed == FailureClass::Handshake {
                        class = FailureClass::Handshake;
                    }
                    continue 'providers;
                }
                Step::OutOfTime => break 'providers,
                Step::Alternative => paths = vec![1],
            }
        }
        for which in paths {
            let label = ready.label(which);
            if Instant::now() >= deadline {
                errors.push(format!("{label}: selection window ended"));
                break 'providers;
            }
            let mut preferred = match (which, ready.preference.as_ref(), plan) {
                (0, Some(preference), Some(plan)) => Some(PreferredAttempt::new(preference, plan)),
                _ => None,
            };
            let (path, endpoint) = ready.path(which);
            let (established_tx, established) = oneshot::channel();
            let ended = drive(
                attempt(inbound, ready, path, endpoint, identity, established_tx),
                established,
                deadline,
                || {
                    if let Some(preferred) = preferred.take() {
                        preferred.report(Outcome::Established);
                    }
                    ready.served(which);
                },
            )
            .await;
            match ended {
                Ended::Clean => return Served::Clean,
                Ended::FailedAfter => return Served::Failed,
                Ended::OutOfTime => {
                    errors.push(format!("{label}: selection window ended"));
                    break 'providers;
                }
                Ended::Before(error) => {
                    let failed = FailureClass::of_setup(&error);
                    errors.push(format!("{label}: {error}"));
                    if failed == FailureClass::Handshake {
                        class = FailureClass::Handshake;
                    }
                    if let Some(preferred) = preferred {
                        if failed == FailureClass::Handshake {
                            // Reached and refused: the other transport would
                            // be refused the same way (S67-D3a).
                            preferred.report(Outcome::HandshakeFailed);
                            continue 'providers;
                        }
                        preferred.report(Outcome::DialFailed);
                    }
                }
            }
        }
    }
    Served::NoProvider(class, errors.join("; "))
}

/// How one attempt ended, at the Stage27 boundary: before or after the
/// provider's ACK verified.
enum Ended {
    Clean,
    /// Failed after establishment: bytes may have moved, so the local
    /// connection is never tried elsewhere.
    FailedAfter,
    /// Failed before establishment: nothing was read from the local socket.
    Before(io::Error),
    OutOfTime,
}

/// Runs `attempt` until it ends or the selection window does, calling
/// `on_established` once if the session was established.
async fn drive(
    attempt: impl std::future::Future<Output = io::Result<()>>,
    mut established: oneshot::Receiver<()>,
    deadline: Instant,
    on_established: impl FnOnce(),
) -> Ended {
    tokio::pin!(attempt);
    tokio::select! {
        result = &mut attempt => match result {
            Ok(()) => {
                on_established();
                Ended::Clean
            }
            Err(_) if established.try_recv().is_ok() => {
                on_established();
                Ended::FailedAfter
            }
            Err(error) => Ended::Before(error),
        },
        Ok(()) = &mut established => {
            // Committed to this path for the rest of the session.
            on_established();
            match attempt.await {
                Ok(()) => Ended::Clean,
                Err(_) => Ended::FailedAfter,
            }
        }
        _ = sleep_until(deadline) => Ended::OutOfTime,
    }
}

/// What the provider loop does after a race (Stage68).
enum Step {
    Done(Served),
    /// Go on to the next provider; the class of this provider's failure.
    Next(FailureClass),
    /// The selection window ended.
    OutOfTime,
    /// The preferred session failed with no connection made: try the
    /// alternative path on its own, as Stage67 does.
    Alternative,
}

fn refused(error: &io::Error) -> bool {
    FailureClass::of_setup(error) == FailureClass::Handshake
}

/// One connection's race between a provider's two paths, then its session
/// on the winner.
async fn raced_attempt(
    inbound: &mut (impl AsyncRead + AsyncWrite + Unpin),
    ready: &Ready,
    plan: Plan,
    identity: &PeltIdentity,
    deadline: Instant,
    errors: &mut Vec<String>,
) -> Step {
    let Some(preference) = ready.preference.as_ref() else {
        return Step::Alternative;
    };
    let guard = PreferredAttempt::new(preference, plan);
    let raced = tokio::select! {
        raced = race::race(ready.leg(0), || ready.leg(1), race::HEAD_START, refused) => raced,
        _ = sleep_until(deadline) => {
            errors.push(format!("{}: selection window ended", ready.provider.peer));
            return Step::OutOfTime;
        }
    };
    let (which, won, mut guard) = match raced {
        Raced::Preferred { won, raced } => {
            if raced {
                preference.raced(Some(0));
            }
            (0, won, Some(guard))
        }
        Raced::Alternative {
            won,
            preferred,
            raced,
        } => {
            if raced {
                preference.raced(Some(1));
            }
            match preferred {
                Behind::Failed(error) => {
                    errors.push(format!("{}: {error}", ready.label(0)));
                    guard.report(Outcome::DialFailed);
                }
                Behind::Pending(leg) => finish_in_background(preference, guard, leg),
            }
            (1, won, None)
        }
        Raced::Refused {
            error,
            by_preferred,
        } => {
            errors.push(format!(
                "{}: {error}",
                ready.label(if by_preferred { 0 } else { 1 })
            ));
            if by_preferred {
                // Reached and refused: no window, no switch (S67-D3a, S68-D5a).
                guard.report(Outcome::HandshakeFailed);
            }
            // A refused alternative cancelled the preferred leg, whose own
            // result is unknown: the guard reports it as abandoned.
            return Step::Next(FailureClass::Handshake);
        }
        Raced::Failed {
            preferred,
            alternative,
        } => {
            errors.push(format!("{}: {preferred}", ready.label(0)));
            errors.push(format!("{}: {alternative}", ready.label(1)));
            guard.report(Outcome::DialFailed);
            return Step::Next(FailureClass::Dial);
        }
    };
    let (established_tx, established) = oneshot::channel();
    let ended = drive(
        session_on(inbound, ready, which, won, identity, established_tx),
        established,
        deadline,
        || {
            if let Some(guard) = guard.take() {
                guard.report(Outcome::Established);
            }
            ready.served(which);
        },
    )
    .await;
    match ended {
        Ended::Clean => Step::Done(Served::Clean),
        Ended::FailedAfter => Step::Done(Served::Failed),
        Ended::OutOfTime => {
            errors.push(format!("{}: selection window ended", ready.label(which)));
            Step::OutOfTime
        }
        Ended::Before(error) => {
            let failed = FailureClass::of_setup(&error);
            errors.push(format!("{}: {error}", ready.label(which)));
            match (guard, failed) {
                (Some(guard), FailureClass::Handshake) => {
                    guard.report(Outcome::HandshakeFailed);
                    Step::Next(failed)
                }
                (Some(guard), _) => {
                    guard.report(Outcome::DialFailed);
                    Step::Alternative
                }
                (None, _) => Step::Next(failed),
            }
        }
    }
}

/// Bound on a lost preferred dial left running after its connection moved
/// on; the dial's own deadline (5 s) normally ends it first.
const BACKGROUND_BOUND: tokio::time::Duration = tokio::time::Duration::from_secs(10);

/// S68-D4a: the alternative won while the preferred leg was still dialling.
/// The leg goes on, sending nothing naming a target, so its result still
/// reaches the skip window; whatever it yields is closed at once. One per
/// provider at a time: otherwise it is cancelled and reported abandoned.
fn finish_in_background(
    preference: &Arc<Preference>,
    guard: PreferredAttempt,
    leg: Leg<Transport>,
) {
    if !preference.take_background() {
        return;
    }
    let preference = preference.clone();
    tokio::spawn(async move {
        match tokio::time::timeout(BACKGROUND_BOUND, leg).await {
            Ok(Ok(transport)) => {
                transport.close();
                guard.report(Outcome::Established);
            }
            Ok(Err(error)) if refused(&error) => guard.report(Outcome::HandshakeFailed),
            Ok(Err(_)) => guard.report(Outcome::DialFailed),
            Err(_) => drop(guard),
        }
        preference.release_background();
    });
}

/// The session phase on a transport that won the race: OPEN and ACK, then
/// the copy. `established` fires after the ACK verifies and before the
/// first read from `inbound`.
async fn session_on(
    inbound: &mut (impl AsyncRead + AsyncWrite + Unpin),
    ready: &Ready,
    which: usize,
    won: Transport,
    identity: &PeltIdentity,
    established: oneshot::Sender<()>,
) -> io::Result<()> {
    let provider = &ready.provider;
    match won {
        Transport::Quic(connection) => {
            let (connection, send, recv) =
                open_v3_on(connection, &provider.remote, identity, &provider.expected).await?;
            let _close = CloseClientConnection(connection);
            super::fang_accept::commit_current();
            let _ = established.send(());
            proxy_streams(inbound, send, recv)
                .await
                .map_err(|_| hs::rejected())
        }
        Transport::Tcp(transport) => {
            let Path::Tcp(address) = ready.path(which).0 else {
                return Err(hs::rejected());
            };
            let (outbound, key) = open_tcp_session(
                *transport,
                address,
                &provider.remote,
                identity,
                &provider.expected,
                SetupRetry::NotAConnectTimeout,
            )
            .await?;
            super::fang_accept::commit_current();
            let _ = established.send(());
            secure_copy_client_side(inbound, outbound, key).await
        }
    }
}

/// One ordinary session to one provider over `path`. `established` fires
/// after the provider's ACK verifies and before the first read from
/// `inbound`.
async fn attempt(
    inbound: &mut (impl AsyncRead + AsyncWrite + Unpin),
    ready: &Ready,
    path: &Path,
    endpoint: Option<&crate::quic_fang::QuicPeer>,
    identity: &PeltIdentity,
    established: oneshot::Sender<()>,
) -> io::Result<()> {
    let provider = &ready.provider;
    match (path, endpoint) {
        (Path::Tcp(address), _) => {
            // A provider that did not answer within the connect window is
            // not dialled again: the next provider is the retry (Stage48 O1).
            let (outbound, key) = connect_tcp_session(
                address,
                &provider.remote,
                identity,
                &provider.expected,
                SetupRetry::NotAConnectTimeout,
            )
            .await?;
            super::fang_accept::commit_current();
            let _ = established.send(());
            secure_copy_client_side(inbound, outbound, key).await
        }
        (Path::Quic(_), Some(peer)) => {
            let (connection, send, recv) =
                connect_v3_on(peer, &provider.remote, identity, &provider.expected).await?;
            let _close = CloseClientConnection(connection);
            super::fang_accept::commit_current();
            let _ = established.send(());
            proxy_streams(inbound, send, recv)
                .await
                .map_err(|_| hs::rejected())
        }
        (Path::Routed(routed), endpoint) => {
            relay::routed_session(
                inbound,
                routed,
                endpoint,
                &provider.remote,
                identity,
                &provider.expected,
                Some(established),
            )
            .await
        }
        (Path::Quic(_), None) => Err(hs::rejected()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use werewolf_core::{
        pack::TrustLevel,
        route::RouteHop,
        service::{ServiceKind, ServiceProvider},
    };

    fn member(name: &str, address: &str) -> PeerRecord {
        PeerRecord {
            name: name.into(),
            fingerprint: format!("wwp1:{name}"),
            address: address.into(),
            trust: TrustLevel::Packmate,
            public_key_b64: Some(format!("key-{name}")),
        }
    }

    fn web() -> ServiceDefinition {
        ServiceDefinition {
            name: "web".into(),
            peer: "wolf-b".into(),
            target: "127.0.0.1:8001".into(),
            kind: ServiceKind::Tcp,
            fallbacks: vec![
                ServiceProvider {
                    peer: "wolf-c".into(),
                    target: "127.0.0.1:8002".into(),
                },
                ServiceProvider {
                    peer: "wolf-d".into(),
                    target: "127.0.0.1:8003".into(),
                },
            ],
        }
    }

    fn peers() -> Vec<PeerRecord> {
        vec![
            member("wolf-b", "quic://198.51.100.2:9560"),
            member("wolf-c", "tcp://198.51.100.3:8443"),
            member("wolf-d", "tcp://10.0.0.4:8443"),
            member("wolf-r", "quic://198.51.100.9:9560"),
        ]
    }

    #[test]
    fn resolves_every_provider_in_order_with_its_path() {
        let routes = [Route {
            peer: "wolf-d".into(),
            via: "wolf-r".into(),
            hop: RouteHop::Quic,
        }];
        let mut quic = peers();
        quic[1].address = "quic://198.51.100.3:9560".into();
        let providers = resolve(&web(), &quic, &routes, "quic", &Default::default()).unwrap();
        let order: Vec<_> = providers.iter().map(|p| p.peer.as_str()).collect();
        assert_eq!(order, ["wolf-b", "wolf-c", "wolf-d"]);
        assert!(
            matches!(&providers[0].path, Path::Quic(a) if a.initial == ["198.51.100.2:9560".parse::<SocketAddr>().unwrap()] && a.hostname.is_none())
        );
        // A tcp:// provider is never dialled as QUIC: requesting quic for it
        // fails the whole open rather than skipping it.
        assert!(resolve(&web(), &peers(), &[], "quic", &Default::default()).is_err());
        assert!(matches!(&providers[2].path, Path::Routed(r) if r.via == "wolf-r"));
        assert_eq!(providers[1].remote, "127.0.0.1:8002");
        assert_eq!(providers[2].uses(), ["wolf-d", "wolf-r"]);
        assert_eq!(providers[1].expected.fingerprint, "wwp1:wolf-c");
    }

    #[test]
    fn every_provider_must_resolve_and_plain_tcp_is_refused() {
        let all_tcp: Vec<_> = peers()
            .into_iter()
            .map(|mut p| {
                p.address = p.address.replace("quic://", "tcp://");
                p
            })
            .collect();
        assert_eq!(
            resolve(&web(), &all_tcp, &[], "tcp", &Default::default())
                .unwrap()
                .len(),
            3
        );
        let code = |r: Result<Vec<Provider>, (&'static str, String)>| r.err().unwrap().0;
        assert_eq!(
            code(resolve(
                &web(),
                &all_tcp,
                &[],
                "tcp-plain",
                &Default::default()
            )),
            "FANG_INVALID"
        );
        let missing: Vec<_> = all_tcp
            .iter()
            .filter(|p| p.name != "wolf-c")
            .cloned()
            .collect();
        assert_eq!(
            code(resolve(&web(), &missing, &[], "tcp", &Default::default())),
            "FANG_UNKNOWN_PEER"
        );
    }

    /// Stage67: with a transport list, each direct provider gets its
    /// preferred path and the other transport as its alternative (the
    /// `tcp` path from the same `quic://` address); a routed provider keeps
    /// its route's hop with no alternative; a `tcp://`-only peer cannot be
    /// reached over QUIC, so the open fails rather than shrinking the list.
    #[test]
    fn a_transport_list_gives_direct_providers_an_alternative() {
        let mut quic = peers();
        quic[1].address = "quic://198.51.100.3:9560".into();
        let routes = [Route {
            peer: "wolf-d".into(),
            via: "wolf-r".into(),
            hop: RouteHop::Tcp,
        }];
        let providers = resolve(&web(), &quic, &routes, "quic,tcp", &Default::default()).unwrap();
        assert!(matches!(&providers[0].path, Path::Quic(_)));
        assert!(
            matches!(&providers[0].alternative, Some((Path::Tcp(a), order)) if a == "198.51.100.2:9560" && *order == ["quic", "tcp"])
        );
        assert!(matches!(&providers[1].alternative, Some((Path::Tcp(_), _))));
        assert!(matches!(&providers[2].path, Path::Routed(_)));
        assert!(providers[2].alternative.is_none());

        let reversed = resolve(&web(), &quic, &routes, "tcp,quic", &Default::default()).unwrap();
        assert!(matches!(&reversed[0].path, Path::Tcp(_)));
        assert!(
            matches!(&reversed[0].alternative, Some((Path::Quic(_), order)) if *order == ["tcp", "quic"])
        );

        let error = resolve(&web(), &peers(), &routes, "quic,tcp", &Default::default())
            .err()
            .unwrap();
        assert_eq!(error.0, "FANG_BAD_ADDRESS");
        assert!(error.1.contains("wolf-c"), "{}", error.1);
        // Single transports are unchanged: no alternative.
        assert!(resolve(&web(), &quic, &routes, "quic", &Default::default())
            .unwrap()
            .iter()
            .all(|p| p.alternative.is_none()));
    }

    /// Stage46 D3: a QUIC provider given by name takes every address
    /// resolved at open; a name that did not resolve, or was not resolved,
    /// fails the open with its reason.
    #[test]
    fn a_named_quic_provider_is_resolved_at_open() {
        let mut named = peers();
        named[0].address = "quic://provider.stage46:9560".into();
        named[1].address = "quic://198.51.100.3:9560".into();
        named[2].address = "quic://10.0.0.4:9560".into();
        let both: Vec<SocketAddr> = vec![
            "[fd46::2]:9560".parse().unwrap(),
            "198.51.100.2:9560".parse().unwrap(),
        ];
        let resolved = super::super::dial::Resolved::from_entries([(
            "provider.stage46:9560",
            Ok(both.clone()),
        )]);
        let providers = resolve(&web(), &named, &[], "quic", &resolved).unwrap();
        assert!(
            matches!(&providers[0].path, Path::Quic(a) if a.initial == both && a.hostname.as_deref() == Some("provider.stage46:9560"))
        );

        let failed = super::super::dial::Resolved::from_entries([(
            "provider.stage46:9560",
            Err("no such host".into()),
        )]);
        let error = resolve(&web(), &named, &[], "quic", &failed).err().unwrap();
        assert_eq!(error.0, "FANG_BAD_QUIC_ADDRESS");
        assert!(error.1.contains("does not resolve"), "{}", error.1);
        let error = resolve(&web(), &named, &[], "quic", &Default::default())
            .err()
            .unwrap();
        assert!(error.1.contains("retry"), "{}", error.1);
    }
}
