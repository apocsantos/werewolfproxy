use crate::transport::FangTransport;

#[allow(dead_code)]
#[derive(Clone)]
pub(super) struct ExpectedPeerIdentity {
    pub(super) fingerprint: String,
    pub(super) public_key_b64: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum TransportPolicyError {
    BadTcpAddress,
    BadQuicAddress,
}

pub(super) fn select_peer_transport(
    requested: &str,
    peer_address: &str,
) -> Result<FangTransport, TransportPolicyError> {
    match requested {
        "tcp" | "tcp-plain" => {
            let address = peer_address.replace("quic://", "tcp://");
            match parse_fang_transport(&address) {
                Ok(transport @ FangTransport::Tcp(_)) => Ok(transport),
                _ => Err(TransportPolicyError::BadTcpAddress),
            }
        }
        _ => match parse_fang_transport(peer_address) {
            Ok(transport @ FangTransport::Quic(_)) => Ok(transport),
            _ => Err(TransportPolicyError::BadQuicAddress),
        },
    }
}

pub(super) fn is_plain_tcp(requested: &str) -> bool {
    requested == "tcp-plain"
}

pub(super) fn requested_transport(value: Option<&str>) -> String {
    value.unwrap_or("quic").trim().to_string()
}

fn parse_fang_transport(address: &str) -> Result<FangTransport, String> {
    if let Some(rest) = address.strip_prefix("tcp://") {
        return Ok(FangTransport::Tcp(rest.to_string()));
    }

    if let Some(rest) = address.strip_prefix("quic://") {
        return Ok(FangTransport::Quic(rest.to_string()));
    }

    Err("peer address must start with tcp:// or quic://".to_string())
}

/// Stage67 (S67-D2a): the operator's `transport` value, parsed strictly.
/// Exactly `quic`, `tcp` or `tcp-plain`, or an ordered list of the two
/// authenticated transports (`quic,tcp` or `tcp,quic`). Anything else,
/// including a list with `tcp-plain` or a repeat, is refused: before
/// Stage67 an unknown value silently meant QUIC.
pub(crate) fn checked_transport(value: &str) -> Result<String, String> {
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    match parts.as_slice() {
        [one @ ("quic" | "tcp" | "tcp-plain")] => Ok((*one).to_string()),
        [first, second] if parts.contains(&"tcp-plain") => Err(format!(
            "transport {first},{second}: plain TCP cannot be part of a transport list"
        )),
        ["quic", "tcp"] | ["tcp", "quic"] => Ok(parts.join(",")),
        _ => Err(format!(
            "transport {value:?}: expected quic, tcp, tcp-plain, quic,tcp or tcp,quic"
        )),
    }
}

/// The two transports of a list, in the operator's order; `None` for a
/// single transport. `value` has passed [`checked_transport`].
pub(crate) fn transport_list(value: &str) -> Option<[&'static str; 2]> {
    match value {
        "quic,tcp" => Some(["quic", "tcp"]),
        "tcp,quic" => Some(["tcp", "quic"]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_values_are_parsed_strictly() {
        for (value, canonical) in [
            ("quic", "quic"),
            ("tcp", "tcp"),
            ("tcp-plain", "tcp-plain"),
            ("quic,tcp", "quic,tcp"),
            ("tcp, quic", "tcp,quic"),
            (" quic , tcp ", "quic,tcp"),
        ] {
            assert_eq!(
                checked_transport(value).as_deref(),
                Ok(canonical),
                "{value}"
            );
        }
        for value in [
            "",
            "bogus",
            "QUIC",
            "quic,quic",
            "tcp,tcp",
            "quic,tcp-plain",
            "tcp-plain,tcp",
            "quic,tcp,quic",
            "quic,",
            ",tcp",
            "udp",
        ] {
            assert!(checked_transport(value).is_err(), "{value:?} accepted");
        }
        assert!(checked_transport("quic,tcp-plain")
            .unwrap_err()
            .contains("plain TCP cannot"));
        assert_eq!(transport_list("quic,tcp"), Some(["quic", "tcp"]));
        assert_eq!(transport_list("tcp,quic"), Some(["tcp", "quic"]));
        assert_eq!(transport_list("quic"), None);
    }
}
