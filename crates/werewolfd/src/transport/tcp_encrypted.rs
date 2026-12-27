use crate::authority::{AuthorityTcpStream, AuthorityWriter, SessionLease, Transport};
use crate::{admission::HandshakePermit, handshake as hs, state::DaemonState};
use base64::{engine::general_purpose::STANDARD, Engine};
use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Key, Nonce,
};
use rand_core::{OsRng, RngCore};
use rustls::pki_types::ServerName;
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{self, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Mutex,
};
use tokio_rustls::{
    client::TlsStream as ClientTlsStream, server::TlsStream as ServerTlsStream, TlsAcceptor,
    TlsConnector,
};
use werewolf_core::pelt::PeltIdentity;
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret};
use zeroize::Zeroizing;

/// Liveness for encrypted-TCP sessions, enforced by the kernel rather than
/// by an application frame timeout. An idle session stays open while the
/// peer answers keep-alive probes; a peer that stops answering is dropped
/// after about KEEPALIVE_IDLE + KEEPALIVE_INTERVAL * KEEPALIVE_RETRIES, and
/// data left unacknowledged for TCP_USER_TIMEOUT closes the connection.
const KEEPALIVE_IDLE: Duration = Duration::from_secs(30);
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(10);
const KEEPALIVE_RETRIES: u32 = 3;
const TCP_USER_TIMEOUT: Duration = Duration::from_secs(60);

pub(super) fn configure_liveness(stream: &TcpStream) -> io::Result<()> {
    let socket = socket2::SockRef::from(stream);
    socket.set_tcp_keepalive(
        &socket2::TcpKeepalive::new()
            .with_time(KEEPALIVE_IDLE)
            .with_interval(KEEPALIVE_INTERVAL)
            .with_retries(KEEPALIVE_RETRIES),
    )?;
    socket.set_tcp_user_timeout(Some(TCP_USER_TIMEOUT))
}

/// Both ends of an encrypted-TCP session (Stage32 F4): no Nagle delay, then
/// the liveness settings. Handshake messages are small writes; with Nagle a
/// write waits for the ACK of the previous one, one round trip each, and on
/// a slow path that time comes out of the receiver's 5 s setup window.
fn configure_session_socket(stream: &TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)?;
    configure_liveness(stream)
}

#[cfg(test)]
mod authority_tests;
#[cfg(test)]
mod cancellation_safety_tests;
#[cfg(test)]
mod crypto_hygiene_tests;
#[cfg(test)]
mod frame_write_tests;
#[cfg(test)]
mod liveness_tests;
#[cfg(test)]
mod receiver_auth_tests;
#[cfg(test)]
mod session_end_tests;
#[cfg(test)]
mod setup_retry_tests;
#[cfg(test)]
mod stream_client_tests;

#[cfg(test)]
pub(super) async fn run_fang_listener(
    listen_addr: &str,
    state: Arc<Mutex<DaemonState>>,
) -> io::Result<()> {
    run_fang_listener_with_ready(listen_addr, state, None).await
}

pub(crate) async fn run_fang_listener_with_ready(
    listen_addr: &str,
    state: Arc<Mutex<DaemonState>>,
    mut ready: Option<tokio::sync::oneshot::Sender<io::Result<()>>>,
) -> io::Result<()> {
    let runtime_tls_identity = match crate::state::wait_for_runtime_tls_identity(&state).await {
        Ok(identity) => identity,
        Err(error) => {
            if let Some(ready) = ready.take() {
                let _ = ready.send(Err(io::Error::new(error.kind(), error.to_string())));
            }
            return Err(error);
        }
    };
    let (admission, authority) = {
        let state = state.lock().await;
        (state.admission.clone(), state.inbound_authority.clone())
    };
    let tls_config =
        crate::tls_identity::server_config(&runtime_tls_identity).map_err(|_| hs::rejected())?;
    let tls_acceptor = TlsAcceptor::from(Arc::new(tls_config));
    let listener = match TcpListener::bind(listen_addr)
        .await
        .and_then(|listener| super::dial::clamp_listener(&listener).map(|()| listener))
    {
        Ok(listener) => listener,
        Err(error) => {
            if let Some(ready) = ready.take() {
                let _ = ready.send(Err(io::Error::new(error.kind(), error.to_string())));
            }
            return Err(error);
        }
    };
    if let Some(ready) = ready.take() {
        let _ = ready.send(Ok(()));
    }
    let mut tasks = tokio::task::JoinSet::new();

    loop {
        // Reap ready children before admitting more. Dropping the listener
        // supervisor aborts all owned children; no inbound task is detached.
        let (stream, _) = tokio::select! {
            biased;
            Some(_) = tasks.join_next(), if !tasks.is_empty() => continue,
            accepted = listener.accept() => accepted?,
        };
        if authority.is_locked() || configure_session_socket(&stream).is_err() {
            continue;
        }
        let started = tokio::time::Instant::now();
        let Ok(permit) = admission.handshake() else {
            continue;
        };
        let state_for_client = state.clone();
        let tls_acceptor = tls_acceptor.clone();
        let mut silver = authority.silver_watch();
        // Subscribe before this second check. A Silver transition before the
        // subscription is caught here; one after it is caught by changed().
        if authority.is_locked() {
            continue;
        }

        tasks.spawn(async move {
            let tls_stream = tokio::select! {
                biased;
                _ = silver.changed() => Err(hs::rejected()),
                result = tokio::time::timeout_at(
                    started + hs::READ_WINDOW,
                    tls_acceptor.accept(AuthorityTcpStream::new(stream)),
                ) => result
                    .map_err(|_| hs::rejected())
                    .and_then(|result| result.map_err(|_| hs::rejected())),
            };
            let result = match tls_stream {
                Ok(tls_stream) => tokio::select! {
                    biased;
                    _ = silver.changed() => Err(hs::rejected()),
                    result = handle_fang_pipe(tls_stream, state_for_client, permit, started) => result,
                },
                Err(error) => Err(error),
            };
            let _ = result;
            // Routine unauthenticated failures are intentionally silent. A
            // network peer must not be able to turn handshake failures into
            // unbounded local log volume.
        });
    }
}

async fn handle_fang_pipe(
    mut stream: ServerTlsStream<AuthorityTcpStream>,
    state: Arc<Mutex<DaemonState>>,
    permit: HandshakePermit,
    started: tokio::time::Instant,
) -> io::Result<()> {
    let Some((remote, key, lease)) = tokio::time::timeout_at(
        started + hs::SERVER_WINDOW,
        server_handshake(&mut stream, state, permit, started),
    )
    .await
    .map_err(|_| hs::rejected())??
    else {
        // A Stage24 RPC was answered: end TLS with close_notify.
        return stream.shutdown().await;
    };
    secure_copy_server_side(stream, remote, key, lease).await
}

async fn server_handshake(
    stream: &mut ServerTlsStream<AuthorityTcpStream>,
    state: Arc<Mutex<DaemonState>>,
    mut permit: HandshakePermit,
    started: tokio::time::Instant,
) -> io::Result<Option<(TcpStream, Zeroizing<[u8; 32]>, SessionLease)>> {
    let receiver = state.lock().await.pelt.clone().ok_or_else(hs::rejected)?;
    // The identity and key snapshot travel with this challenge through ACK signing.
    let mut context = hs::TcpChallengeContext::new(receiver)?;
    context.deadline = context.deadline.min(started + hs::READ_WINDOW);
    hs::write(
        stream,
        &context.message,
        hs::CHALLENGE_LIMIT,
        context.deadline,
    )
    .await?;
    let line = hs::read_line(stream, hs::MESSAGE_LIMIT, context.deadline).await?;
    if hs::command(&line)? == hs::TCP_RPC {
        // Stage24 RPC: answered in place; no target, lease or ACK.
        let rpc: hs::TcpRpc = hs::parse(&line)?;
        crate::discovery::answer_tcp(stream, &rpc, &mut context, &state, &mut permit, started)
            .await?;
        return Ok(None);
    }
    let open: hs::TcpOpen = hs::parse(&line)?;
    let retained = open.transcript()?;
    let authority = {
        let st = state.lock().await;
        hs::require(
            st.peers
                .iter()
                .any(|p| p.fingerprint == open.sender_fingerprint),
        )?;
        st.inbound_authority.clone()
    };
    context.check(&open)?;
    hs::verify(&open.sender_pubkey, &retained, &open.signature)?;
    permit.authenticated(&open.sender_fingerprint)?;
    context.consume(&open)?;
    let _target_work = permit.target_work(&open.sender_fingerprint)?;
    let ticket = authority.ticket(&open.sender_fingerprint)?;
    let lease = authority.reserve(ticket, Transport::Tcp)?;
    // Place the sender authority gate beneath rustls before target admission or
    // ACK. Buffered TLS ciphertext can therefore never bypass a later revoke.
    stream.get_mut().0.authorize(lease.clone())?;

    tokio::select! {
        biased;
        _ = lease.cancelled() => Err(hs::rejected()),
        result = async {
    let server_secret = StaticSecret::from(hs::random::<32>()?);
    let server_public = X25519PublicKey::from(&server_secret);
    let key = derive_shared_key(&server_secret, &open.client_x25519)?;
    let policy = state.lock().await.target_policy.clone();
    let target_deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let authorized_targets = tokio::time::timeout_at(
        target_deadline,
        crate::target_policy::authorize(&policy, &open.sender_fingerprint, &open.remote),
    )
    .await
    .map_err(|_| hs::rejected())?
    .map_err(|_| hs::rejected())?;
    let remote = tokio::time::timeout_at(
        target_deadline,
        lease.connect_poll(TcpStream::connect(authorized_targets.as_slice())),
    )
    .await
    .map_err(|_| hs::rejected())??;
    // The target connection gets the session sockets' kernel liveness bounds
    // (not their TCP_NODELAY). On a relay it is the WAN hop to the
    // destination: without them a dead path holds the session and its lease
    // until the kernel's retransmission limit (Stage39 M1). Fails closed:
    // no publication, no ACK.
    configure_liveness(&remote).map_err(|_| hs::rejected())?;
    // Publication and every subsequent submission share the authority gate.
    // A target connected before a concurrent revoke is closed without an ACK.
    lease.publish()?;
    let ack = hs::TcpAck::new(
        &open,
        &retained,
        &context.receiver,
        server_public.as_bytes(),
    )?;
    hs::write(stream, &ack, hs::MESSAGE_LIMIT, started + hs::SERVER_WINDOW).await?;
    Ok(Some((remote, key, lease.clone())))
        } => result,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_local_fang_forwarder(
    fang_id: &str,
    local: &str,
    peer_addr: &str,
    remote: &str,
    identity: PeltIdentity,
    cancellation: crate::fang_registry::FangCancellation,
    ready: tokio::sync::oneshot::Sender<io::Result<()>>,
    expected_peer: crate::policy::ExpectedPeerIdentity,
) -> io::Result<()> {
    let admission = match cancellation.register_quota(vec![vec![&expected_peer]]) {
        Ok(admission) => admission,
        Err(error) => {
            let _ = ready.send(Err(error));
            return Ok(());
        }
    };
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
    println!("🦷 {} listening locally on {}", fang_id, local);

    let mut acceptor = super::fang_accept::FangAcceptor::new_listener(listener, fang_id);
    loop {
        let (mut inbound, _, slot) = acceptor.accept().await;
        if inbound.arm_reset_on_close().is_err() {
            continue;
        }
        let peer_addr = peer_addr.to_string();
        let remote = remote.to_string();
        let identity = identity.clone();
        let expected_peer = expected_peer.clone();
        let health = cancellation.health();
        let admission = admission.clone();

        cancellation.spawn(async move {
            // Evicted (Stage43) or failed: the socket stays armed and the
            // application sees a reset.
            let result = slot
                .serve(async {
                    let _reservation = admission
                        .reserve_reclaim(0, tokio::time::Instant::now() + hs::READ_WINDOW)
                        .await
                        .inspect_err(|error| health.setup_failed(error))?;
                    pipe_one_fang_connection(
                        &mut inbound,
                        &peer_addr,
                        &remote,
                        identity,
                        expected_peer,
                        &health,
                    )
                    .await
                })
                .await;
            if matches!(result, Some(Ok(()))) {
                let _ = inbound.disarm_reset_on_close();
            }
        });
    }
}

async fn pipe_one_fang_connection(
    inbound: &mut (impl AsyncRead + AsyncWrite + Unpin),
    peer_addr: &str,
    remote: &str,
    identity: PeltIdentity,
    expected_peer: crate::policy::ExpectedPeerIdentity,
    health: &super::fang_health::FangHealth,
) -> io::Result<()> {
    let (outbound, key) = connect_tcp_session(
        peer_addr,
        remote,
        &identity,
        &expected_peer,
        SetupRetry::BeforeChallenge,
    )
    .await
    .inspect_err(|error| health.setup_failed(error))?;
    super::fang_accept::commit_current();
    secure_copy_client_side(inbound, outbound, key).await
}

/// An initiator's encrypted-TCP session: TCP, pinned TLS and the client
/// handshake, with at most one retry of the setup (Stage32 F1).
///
/// Only a failure before the first byte of the receiver's challenge is
/// retried: TCP connect, TLS at the transport level (timeout, reset or
/// close; never a TLS alert or a pinning failure), or a receiver that closed
/// before it spoke. Under TLS 1.3 this initiator's TLS completes before the
/// receiver's does, and the challenge is the first sign that the receiver's
/// own TLS accept completed. Until then this initiator has sent no Werewolf
/// handshake message and nothing has been read from the local application,
/// so the retry is a fresh, independent session: new TCP, new TLS, new
/// challenge. The receiver, its TLS-accept window and every handshake
/// message are unchanged.
///
/// `retry` says whether a TCP connect that timed out is among those
/// failures (Stage48 O1): on the direct Fang it is, in failover it is not,
/// since there the next provider is the retry.
pub(crate) async fn connect_tcp_session(
    peer_addr: &str,
    remote: &str,
    identity: &PeltIdentity,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
    retry: SetupRetry,
) -> io::Result<(ClientTlsStream<TcpStream>, Zeroizing<[u8; 32]>)> {
    match tcp_session_attempt(peer_addr, remote, identity, expected_peer, retry).await {
        Err(Setup::Retry(_)) => {
            tcp_session_attempt(peer_addr, remote, identity, expected_peer, retry)
                .await
                .map_err(Setup::into_error)
        }
        result => result.map_err(Setup::into_error),
    }
}

/// Which setup failures `connect_tcp_session` retries once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupRetry {
    /// Every failure before the receiver's challenge (Stage32 F1): the
    /// direct encrypted-TCP Fang.
    BeforeChallenge,
    /// The same, except a TCP connect that timed out: a peer that did not
    /// answer within the connect window is not dialled again. Failover's
    /// encrypted-TCP leg (Stage48 O1).
    NotAConnectTimeout,
}

/// How a failed TCP connect counts for the retry.
fn connect_failure(error: io::Error, retry: SetupRetry) -> Setup {
    if retry == SetupRetry::NotAConnectTimeout && error.kind() == io::ErrorKind::TimedOut {
        Setup::Final(error)
    } else {
        Setup::Retry(error)
    }
}

/// How one session attempt failed: before the receiver's challenge began
/// (may be retried once) or not.
enum Setup {
    Retry(io::Error),
    Final(io::Error),
}

impl Setup {
    fn into_error(self) -> io::Error {
        match self {
            Self::Retry(error) | Self::Final(error) => error,
        }
    }
}

async fn tcp_session_attempt(
    peer_addr: &str,
    remote: &str,
    identity: &PeltIdentity,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
    retry: SetupRetry,
) -> Result<(ClientTlsStream<TcpStream>, Zeroizing<[u8; 32]>), Setup> {
    let outbound = tcp_transport_attempt(peer_addr, expected_peer, retry).await?;
    tcp_session_on(outbound, remote, identity, expected_peer).await
}

/// The transport phase of one attempt: TCP connect and TLS pinned to the
/// selected peer. Nothing naming a target has been sent when it ends.
async fn tcp_transport_attempt(
    peer_addr: &str,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
    retry: SetupRetry,
) -> Result<ClientTlsStream<TcpStream>, Setup> {
    let connector = selected_peer_connector(expected_peer).map_err(Setup::Final)?;
    let stream = open_tcp(peer_addr)
        .await
        .map_err(|error| connect_failure(error, retry))?;
    let server_ip = stream.peer_addr().map_err(Setup::Retry)?.ip();
    tokio::time::timeout(
        hs::READ_WINDOW,
        connector.connect(ServerName::from(server_ip), stream),
    )
    .await
    .map_err(|_| Setup::Retry(hs::rejected()))?
    // tokio-rustls reports TLS errors (alerts, a certificate that fails the
    // pin) as InvalidData; anything else is the transport.
    .map_err(|error| match error.kind() {
        io::ErrorKind::InvalidData => Setup::Final(hs::rejected()),
        _ => Setup::Retry(hs::rejected()),
    })
}

/// The session phase over a pinned TLS stream: challenge, OPEN, ACK.
async fn tcp_session_on(
    mut outbound: ClientTlsStream<TcpStream>,
    remote: &str,
    identity: &PeltIdentity,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
) -> Result<(ClientTlsStream<TcpStream>, Zeroizing<[u8; 32]>), Setup> {
    let mut challenge_bytes = 0;
    match client_handshake_counted(
        &mut outbound,
        remote,
        identity,
        expected_peer,
        &mut challenge_bytes,
    )
    .await
    {
        Ok(key) => Ok((outbound, key)),
        Err(error) if challenge_bytes == 0 => Err(Setup::Retry(error)),
        Err(error) => Err(Setup::Final(error)),
    }
}

/// Stage68: an encrypted-TCP transport phase that has completed, and
/// whether its one setup retry (`connect_tcp_session`) was already used.
pub(crate) struct TcpTransport {
    stream: ClientTlsStream<TcpStream>,
    retried: bool,
}

/// Stage68: `connect_tcp_session` up to the end of TLS, with the same
/// single retry. The session follows with `open_tcp_session`.
pub(crate) async fn connect_tcp_transport(
    peer_addr: &str,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
    retry: SetupRetry,
) -> io::Result<TcpTransport> {
    match tcp_transport_attempt(peer_addr, expected_peer, retry).await {
        Ok(stream) => Ok(TcpTransport {
            stream,
            retried: false,
        }),
        Err(Setup::Retry(_)) => tcp_transport_attempt(peer_addr, expected_peer, retry)
            .await
            .map(|stream| TcpTransport {
                stream,
                retried: true,
            })
            .map_err(Setup::into_error),
        Err(Setup::Final(error)) => Err(error),
    }
}

/// Stage68: the session over a completed transport phase. A failure before
/// the receiver's challenge repeats the whole attempt once, unless the
/// transport phase already used the retry, exactly as `connect_tcp_session`.
pub(crate) async fn open_tcp_session(
    transport: TcpTransport,
    peer_addr: &str,
    remote: &str,
    identity: &PeltIdentity,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
    retry: SetupRetry,
) -> io::Result<(ClientTlsStream<TcpStream>, Zeroizing<[u8; 32]>)> {
    match tcp_session_on(transport.stream, remote, identity, expected_peer).await {
        Err(Setup::Retry(_)) if !transport.retried => {
            tcp_session_attempt(peer_addr, remote, identity, expected_peer, retry)
                .await
                .map_err(Setup::into_error)
        }
        result => result.map_err(Setup::into_error),
    }
}

/// Counts the bytes read through it, so that a failed challenge read can
/// tell whether the receiver had begun its challenge.
struct CountingReader<'a, S> {
    inner: &'a mut S,
    count: &'a mut usize,
}

impl<S: AsyncRead + Unpin> AsyncRead for CountingReader<'_, S> {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<io::Result<()>> {
        let before = buf.filled().len();
        let result = std::pin::Pin::new(&mut *self.inner).poll_read(cx, buf);
        *self.count += buf.filled().len() - before;
        result
    }
}

/// The client side of the encrypted-TCP handshake (challenge, signed OPEN,
/// verified ACK) over an already authenticated TLS stream. Generic over the
/// stream so the same bytes can travel through a relay (Stage26); the
/// transcripts are those of `hs::TcpOpen` and `hs::TcpAck`, unchanged.
pub(crate) async fn client_handshake<S>(
    outbound: &mut S,
    remote: &str,
    identity: &PeltIdentity,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
) -> io::Result<Zeroizing<[u8; 32]>>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    client_handshake_counted(outbound, remote, identity, expected_peer, &mut 0).await
}

/// `client_handshake`, also reporting in `challenge_bytes` how many bytes
/// of the receiver's challenge arrived.
async fn client_handshake_counted<S>(
    outbound: &mut S,
    remote: &str,
    identity: &PeltIdentity,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
    challenge_bytes: &mut usize,
) -> io::Result<Zeroizing<[u8; 32]>>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let deadline = tokio::time::Instant::now() + hs::CLIENT_WINDOW;
    tokio::time::timeout_at(deadline, async {
        let challenge: hs::TcpChallenge = hs::read(
            &mut CountingReader {
                inner: &mut *outbound,
                count: challenge_bytes,
            },
            hs::CHALLENGE_LIMIT,
            (tokio::time::Instant::now() + hs::READ_WINDOW).min(deadline),
        )
        .await?;
        challenge.validate()?;
        hs::require(challenge.receiver_fingerprint == expected_peer.fingerprint)?;
        let client_secret = StaticSecret::from(hs::random::<32>()?);
        let client_public = X25519PublicKey::from(&client_secret);
        let open = hs::TcpOpen::new(identity, &challenge, remote, client_public.as_bytes())?;
        let retained = open.transcript()?;
        hs::write(outbound, &open, hs::MESSAGE_LIMIT, deadline).await?;
        let ack: hs::TcpAck = hs::read(outbound, hs::MESSAGE_LIMIT, deadline).await?;
        hs::require(ack.receiver_fingerprint == expected_peer.fingerprint)?;
        hs::verify(
            &ack.receiver_pubkey,
            &ack.transcript(&open, &retained)?,
            &ack.signature,
        )?;
        derive_shared_key(&client_secret, &ack.server_x25519)
    })
    .await
    .map_err(|_| hs::rejected())?
}

pub(crate) async fn connect_authenticated_tcp(
    peer_addr: &str,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
) -> io::Result<ClientTlsStream<TcpStream>> {
    // Validate and construct exact selected-peer trust before opening a TCP
    // socket. Historical fingerprint-only Pack entries therefore fail closed
    // without sending transport or application bytes.
    let connector = selected_peer_connector(expected_peer)?;
    let stream = open_tcp(peer_addr).await?;
    let server_ip = stream.peer_addr()?.ip();
    tls_connect(&connector, stream, server_ip).await
}

/// The initiator's TCP connection, with the session liveness settings.
/// Every address `peer_addr` names is raced inside the 5 s window (Stage46).
async fn open_tcp(peer_addr: &str) -> io::Result<TcpStream> {
    let stream = tokio::time::timeout_at(
        super::fang_accept::dial_deadline(Duration::from_secs(5)),
        super::dial::connect_tcp(peer_addr),
    )
    .await
    .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "tcp connect timeout"))??;
    configure_session_socket(&stream)?;
    Ok(stream)
}

/// TLS pinned to the selected peer over an existing byte stream instead of
/// a socket this function opens. `server_ip` is the peer's address from its
/// Pack record, used as the TLS server name exactly as
/// `connect_authenticated_tcp` uses the socket's peer address. Liveness is
/// the carrying stream's job.
pub(crate) async fn connect_authenticated_over<S>(
    stream: S,
    server_ip: std::net::IpAddr,
    expected_peer: &crate::policy::ExpectedPeerIdentity,
) -> io::Result<ClientTlsStream<S>>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let connector = selected_peer_connector(expected_peer)?;
    tls_connect(&connector, stream, server_ip).await
}

fn selected_peer_connector(
    expected_peer: &crate::policy::ExpectedPeerIdentity,
) -> io::Result<TlsConnector> {
    let config = crate::tls_identity::client_config_for_selected_peer_key(
        expected_peer.public_key_b64.as_deref(),
    )
    .map_err(|_| hs::rejected())?;
    Ok(TlsConnector::from(Arc::new(config)))
}

async fn tls_connect<S>(
    connector: &TlsConnector,
    stream: S,
    server_ip: std::net::IpAddr,
) -> io::Result<ClientTlsStream<S>>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    tokio::time::timeout(
        hs::READ_WINDOW,
        connector.connect(ServerName::from(server_ip), stream),
    )
    .await
    .map_err(|_| hs::rejected())?
    .map_err(|_| hs::rejected())
}

/// Copies between the local application stream and an established
/// encrypted-TCP session. `inbound` is the accepted local socket, or for a
/// routed Fang (Stage26) the pipe that carries the inner session.
pub(crate) async fn secure_copy_client_side<I, S>(
    inbound: &mut I,
    outbound: S,
    key: Zeroizing<[u8; 32]>,
) -> io::Result<()>
where
    I: AsyncRead + AsyncWrite + Unpin,
    S: AsyncRead + AsyncWrite + Unpin,
{
    // Local activity, for Stage43 idle eviction.
    let (mut in_r, mut in_w) = tokio::io::split(super::fang_accept::Tracked::new(inbound));
    let (mut out_r, mut out_w) = tokio::io::split(outbound);

    let client_to_server = async {
        let mut buf = Zeroizing::new(vec![0u8; 1400]);
        let mut counter = 0u64;
        loop {
            let n = in_r.read(&mut buf).await?;
            if n == 0 {
                out_w.shutdown().await?;
                return Ok::<(), io::Error>(());
            }
            // This future owns the read, counter and writer across every poll.
            // Once plaintext is consumed, its frame cannot be abandoned while
            // the session continues.
            write_encrypted_frame(&mut out_w, &key, 0, &mut counter, &buf[..n]).await?;
        }
    };

    let server_to_client = async {
        let mut counter = 0u64;
        // No application idle timeout: an idle session lives as long as
        // the kernel liveness checks in configure_liveness succeed.
        loop {
            match read_frame_or_end(&mut out_r, &key, 1, &mut counter).await? {
                Some(plaintext) => {
                    let plaintext = Zeroizing::new(plaintext);
                    in_w.write_all(&plaintext).await?;
                    in_w.flush().await?;
                }
                None => {
                    in_w.shutdown().await?;
                    return Ok::<(), io::Error>(());
                }
            }
        }
    };

    tokio::pin!(client_to_server, server_to_client);
    // A single select! keeps both directional futures alive across polls.
    // Only remote EOF or a real error ends the peer direction; local EOF
    // leaves the reverse future running to drain the response.
    tokio::select! {
        result = &mut server_to_client => result,
        result = &mut client_to_server => {
            result?;
            server_to_client.await
        }
    }
}

async fn secure_copy_server_side(
    stream: ServerTlsStream<AuthorityTcpStream>,
    mut remote_stream: TcpStream,
    key: Zeroizing<[u8; 32]>,
    lease: SessionLease,
) -> io::Result<()> {
    super::arm_reset_on_close(&remote_stream)?;
    let (mut fang_r, fang_w) = tokio::io::split(stream);
    // Borrowed halves: no implicit FIN to the target when the session fails.
    let (mut remote_r, remote_w) = remote_stream.split();
    let mut fang_w = fang_w;
    let mut remote_w = AuthorityWriter::new(remote_w, lease.clone());

    let client_to_remote = async {
        let mut counter = 0u64;

        // As on the client side, idle liveness is the kernel's job.
        loop {
            match read_frame_or_end(&mut fang_r, &key, 0, &mut counter).await? {
                Some(plaintext) => {
                    let plaintext = Zeroizing::new(plaintext);
                    remote_w.write_all(&plaintext).await?;
                    remote_w.flush().await?;
                }
                None => {
                    let _ = remote_w.shutdown().await;
                    return Ok::<(), io::Error>(());
                }
            }
        }
    };

    let remote_to_client = async {
        let mut buf = Zeroizing::new(vec![0u8; 1400]);
        let mut counter = 0u64;

        loop {
            let n = remote_r.read(&mut buf).await?;
            if n == 0 {
                let _ = fang_w.shutdown().await;
                return Ok::<(), io::Error>(());
            }

            write_encrypted_frame(&mut fang_w, &key, 1, &mut counter, &buf[..n]).await?;
        }
    };

    let result = tokio::select! {
        biased;
        _ = lease.cancelled() => Err(hs::rejected()),
        result = async { tokio::try_join!(client_to_remote, remote_to_client).map(|_| ()) } => result,
    };
    if result.is_ok() {
        super::disarm_reset_on_close(&remote_stream)?;
    }
    result
}

async fn write_encrypted_frame<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    key: &[u8; 32],
    direction: u8,
    counter: &mut u64,
    plaintext: &[u8],
) -> io::Result<()> {
    const MIN_FRAME_SIZE: usize = 768;
    const MAX_FRAME_SIZE: usize = 2048;
    const STEP: usize = 128;

    if plaintext.len() > MAX_FRAME_SIZE - 2 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "plaintext frame exceeds hide limit",
        ));
    }

    let minimum_needed = plaintext.len() + 2;
    let min_bucket = minimum_needed.max(MIN_FRAME_SIZE);
    let buckets = ((MAX_FRAME_SIZE - min_bucket) / STEP) + 1;

    let random_bucket = if buckets > 1 {
        (OsRng.next_u32() as usize) % buckets
    } else {
        0
    };

    let frame_size = min_bucket + (random_bucket * STEP);

    let mut padded_plaintext = Zeroizing::new(Vec::with_capacity(frame_size));
    padded_plaintext.extend_from_slice(&(plaintext.len() as u16).to_be_bytes());
    padded_plaintext.extend_from_slice(plaintext);
    padded_plaintext.resize(frame_size, 0);

    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce_bytes = make_nonce(direction, *counter);
    *counter += 1;

    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), padded_plaintext.as_ref())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "encrypt failed"))?;

    // Keep the Stage10 byte stream unchanged while submitting this bounded
    // inner frame to outer TLS in one write. Do not queue across frames: the
    // authority gate below rustls must still check each submission poll.
    let mut frame = Vec::with_capacity(4 + ciphertext.len());
    frame.extend_from_slice(&(ciphertext.len() as u32).to_be_bytes());
    frame.extend_from_slice(&ciphertext);
    writer.write_all(&frame).await?;
    writer.flush().await?;

    Ok(())
}

/// Like `read_frame_or_end`, with a clean end reported as `UnexpectedEof`.
#[cfg(test)]
async fn read_encrypted_frame<R: AsyncReadExt + Unpin>(
    reader: &mut R,
    key: &[u8; 32],
    direction: u8,
    counter: &mut u64,
) -> io::Result<Vec<u8>> {
    read_frame_or_end(reader, key, direction, counter)
        .await?
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "closed"))
}

/// Reads one frame, or `None` if the peer ended this direction cleanly. A
/// clean end exists only at a frame boundary after TLS `close_notify`, where
/// tokio-rustls reads `Ok(0)`. A TCP close without `close_notify` (rustls
/// `UnexpectedEof`), any I/O error and an end inside the length prefix are
/// errors, so the caller resets instead of passing on a clean EOF
/// (docs/SESSION_END_SIGNALLING_PROPOSAL.md, gap 3).
async fn read_frame_or_end<R: AsyncReadExt + Unpin>(
    reader: &mut R,
    key: &[u8; 32],
    direction: u8,
    counter: &mut u64,
) -> io::Result<Option<Vec<u8>>> {
    let mut len_buf = [0u8; 4];

    if reader.read(&mut len_buf[..1]).await? == 0 {
        return Ok(None);
    }
    reader.read_exact(&mut len_buf[1..]).await?;

    let len = usize::try_from(u32::from_be_bytes(len_buf)).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "frame length is not representable",
        )
    })?;

    if len > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }

    let mut ciphertext = vec![0u8; len];
    reader.read_exact(&mut ciphertext).await?;

    let cipher = ChaCha20Poly1305::new(Key::from_slice(key));
    let nonce_bytes = make_nonce(direction, *counter);
    *counter += 1;

    let padded_plaintext = Zeroizing::new(
        cipher
            .decrypt(Nonce::from_slice(&nonce_bytes), ciphertext.as_ref())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "decrypt failed"))?,
    );

    if padded_plaintext.len() < 2 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "bad frame"));
    }

    let real_len = u16::from_be_bytes([padded_plaintext[0], padded_plaintext[1]]) as usize;

    if real_len > padded_plaintext.len() - 2 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "bad plaintext length",
        ));
    }

    Ok(Some(padded_plaintext[2..2 + real_len].to_vec()))
}

fn derive_shared_key(
    secret: &StaticSecret,
    peer_public_b64: &str,
) -> io::Result<Zeroizing<[u8; 32]>> {
    let peer_bytes = STANDARD
        .decode(peer_public_b64)
        .map_err(|_| hs::rejected())?;

    let peer_arr: [u8; 32] = peer_bytes.try_into().map_err(|_| hs::rejected())?;

    let peer_public = X25519PublicKey::from(peer_arr);
    let shared = secret.diffie_hellman(&peer_public);
    // Both TCP handshake roles use this function. A low-order peer point can
    // produce the public all-zero value; it must never enter the session KDF.
    hs::require(shared.as_bytes() != &[0u8; 32])?;

    // The first 32 XOF bytes are exactly BLAKE3's ordinary 32-byte digest.
    // Write them directly into a drop-wiped owner instead of leaving an
    // additional application-owned raw digest copy on the stack.
    let mut key = Zeroizing::new([0u8; 32]);
    let mut hasher = blake3::Hasher::new();
    hasher.update(shared.as_bytes());
    hasher.finalize_xof().fill(&mut key[..]);
    Ok(key)
}

fn make_nonce(direction: u8, counter: u64) -> [u8; 12] {
    let mut nonce = [0u8; 12];
    nonce[0] = direction;
    nonce[4..12].copy_from_slice(&counter.to_be_bytes());
    nonce
}
