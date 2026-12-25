//! Stage68 M1: one QUIC connection to a Werewolf receiver that completes the
//! handshake and opens no stream, as a lost Stage68 race would leave it.
//!
//!     stage68-preopen-quic HOST:PORT HOLD_S
//!
//! Like Werewolf's initiator it offers no ALPN and names the server by its IP
//! address. The certificate is not checked: what the receiver sees does not
//! depend on it. With HOLD_S 0 the connection is closed (code 0x575703, the
//! Werewolf reject code) as soon as the handshake completes; otherwise it is
//! held, sending nothing, until the receiver closes it or HOLD_S ends.
//! Prints one JSON line.

use quinn::{ClientConfig, Endpoint};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use std::{net::SocketAddr, sync::Arc, time::Duration, time::Instant};

#[derive(Debug)]
struct Unchecked;

impl ServerCertVerifier for Unchecked {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn verify_tls13_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let address: SocketAddr = args[1].parse().expect("HOST:PORT");
    let hold: f64 = args[2].parse().expect("HOLD_S");
    let started = Instant::now();
    let secs = |at: Instant| (at.duration_since(started).as_secs_f64() * 1000.0).round() / 1000.0;
    let _ =
        rustls::crypto::CryptoProvider::install_default(rustls::crypto::ring::default_provider());
    let crypto = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Unchecked))
        .with_no_client_auth();
    let mut endpoint = Endpoint::client("0.0.0.0:0".parse().unwrap()).expect("endpoint");
    endpoint.set_default_client_config(ClientConfig::new(Arc::new(
        quinn::crypto::rustls::QuicClientConfig::try_from(crypto).expect("quic config"),
    )));
    let connecting = endpoint
        .connect(address, &address.ip().to_string())
        .expect("connect");
    let connection = match tokio::time::timeout(Duration::from_secs(5), connecting).await {
        Ok(Ok(connection)) => connection,
        Ok(Err(error)) => {
            println!("{{\"tls_ok\": false, \"error\": \"{error}\"}}");
            return;
        }
        Err(_) => {
            println!("{{\"tls_ok\": false, \"error\": \"timeout\"}}");
            return;
        }
    };
    let tls_s = secs(Instant::now());
    if hold <= 0.0 {
        connection.close(0x575703u32.into(), b"");
        let _ = tokio::time::timeout(Duration::from_secs(2), endpoint.wait_idle()).await;
        println!("{{\"tls_ok\": true, \"tls_s\": {tls_s}}}");
        return;
    }
    match tokio::time::timeout(Duration::from_secs_f64(hold), connection.closed()).await {
        Ok(reason) => println!(
            "{{\"tls_ok\": true, \"tls_s\": {tls_s}, \"closed_by_receiver_s\": {}, \"close\": \"{}\"}}",
            secs(Instant::now()),
            reason.to_string().replace('"', "'")
        ),
        Err(_) => {
            connection.close(0x575703u32.into(), b"");
            println!("{{\"tls_ok\": true, \"tls_s\": {tls_s}, \"closed_by_receiver_s\": null}}");
        }
    }
}
