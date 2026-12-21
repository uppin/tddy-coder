//! Whether a request came from the machine this process runs on.
//!
//! A secret typed by the operator — a credential vault passphrase, an SSH key passphrase — may
//! cross only a link that never leaves this machine. The answer is read from what the receiving
//! host stamped on the request ([`RequestMetadata`]), never from the request's own bytes, and it
//! fails closed: a transport that can carry a caller from elsewhere is elsewhere.

use crate::message::{RequestMetadata, RequestTransport};
use crate::status::Status;

/// Where a request's caller is, as far as a secret is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallerLocality {
    /// The caller is on this machine: the host application's own webview, a co-located process,
    /// a call in code, or a loopback HTTP connection that no proxy relayed.
    ThisMachine,
    /// The caller may be anywhere else.
    Elsewhere,
}

/// Where the caller of a request stamped with `metadata` is.
///
/// `InProcess`, `UnixSocket` and `Direct` are this machine. `Http` is this machine only when the
/// server knew the connection, its peer is a loopback address, and no forwarding header was
/// present. `LiveKit`, `Grpc` and `Pipe` are elsewhere.
pub fn caller_locality(metadata: &RequestMetadata) -> CallerLocality {
    match metadata.transport() {
        RequestTransport::InProcess | RequestTransport::UnixSocket | RequestTransport::Direct => {
            CallerLocality::ThisMachine
        }
        RequestTransport::LiveKit | RequestTransport::Grpc | RequestTransport::Pipe => {
            CallerLocality::Elsewhere
        }
        RequestTransport::Http => match metadata.http_caller() {
            Some(caller) if !caller.forwarded && caller.peer.ip().is_loopback() => {
                CallerLocality::ThisMachine
            }
            _ => CallerLocality::Elsewhere,
        },
    }
}

/// Refuse a request that carries `what` (e.g. "a credential vault passphrase") unless its caller is
/// on this machine — with `permission_denied` naming `what` and where it can be typed instead.
pub fn require_this_machine(metadata: &RequestMetadata, what: &str) -> Result<(), Status> {
    match caller_locality(metadata) {
        CallerLocality::ThisMachine => Ok(()),
        CallerLocality::Elsewhere => Err(Status::permission_denied(format!(
            "{what} is accepted only on this daemon's machine: type it in Tddy Desktop, or in \
             the dashboard opened at localhost on the daemon's host"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::Code;
    use pretty_assertions::assert_eq;
    use std::net::SocketAddr;

    fn http_from(peer: &str, forwarded: bool) -> RequestMetadata {
        RequestMetadata::over_http_from(peer.parse::<SocketAddr>().expect("an address"), forwarded)
    }

    #[test]
    fn a_loopback_http_caller_without_a_forwarding_header_is_on_this_machine() {
        // Given HTTP requests on IPv4 and IPv6 loopback connections that no proxy relayed
        let callers = [
            http_from("127.0.0.1:51234", false),
            http_from("127.8.9.10:51234", false),
            http_from("[::1]:51234", false),
        ];

        // When their locality is decided
        let localities: Vec<_> = callers.iter().map(caller_locality).collect();

        // Then every one is this machine
        assert_eq!(localities, vec![CallerLocality::ThisMachine; 3]);
    }

    #[test]
    fn a_lan_http_caller_is_elsewhere() {
        // Given HTTP requests from LAN and public addresses
        let callers = [
            http_from("192.168.1.20:51234", false),
            http_from("10.4.66.10:51234", false),
            http_from("[fe80::1]:51234", false),
            http_from("203.0.113.7:51234", false),
        ];

        // When / Then
        let localities: Vec<_> = callers.iter().map(caller_locality).collect();
        assert_eq!(localities, vec![CallerLocality::Elsewhere; 4]);
    }

    #[test]
    fn an_http_call_whose_server_did_not_know_the_connection_is_elsewhere() {
        // Given an HTTP request stamped without a known peer
        let metadata = RequestMetadata::over(RequestTransport::Http);

        // When / Then it fails closed
        assert_eq!(caller_locality(&metadata), CallerLocality::Elsewhere);
    }

    #[test]
    fn a_forwarded_loopback_request_is_elsewhere() {
        // Given a request a reverse proxy on this machine relayed over loopback
        let metadata = http_from("127.0.0.1:51234", true);

        // When / Then the proxy's caller may be anywhere
        assert_eq!(caller_locality(&metadata), CallerLocality::Elsewhere);
    }

    #[test]
    fn desktop_ipc_unix_socket_and_direct_calls_are_on_this_machine() {
        // Given requests over the in-process bridge, a Unix socket, and a call in code
        let transports = [
            RequestTransport::InProcess,
            RequestTransport::UnixSocket,
            RequestTransport::Direct,
        ];

        // When / Then
        let localities: Vec<_> = transports
            .into_iter()
            .map(|transport| caller_locality(&RequestMetadata::over(transport)))
            .collect();
        assert_eq!(localities, vec![CallerLocality::ThisMachine; 3]);
    }

    #[test]
    fn livekit_grpc_and_pipe_calls_are_elsewhere() {
        // Given requests over transports that can carry a caller from another machine
        let transports = [
            RequestTransport::LiveKit,
            RequestTransport::Grpc,
            RequestTransport::Pipe,
        ];

        // When / Then they fail closed
        let localities: Vec<_> = transports
            .into_iter()
            .map(|transport| caller_locality(&RequestMetadata::over(transport)))
            .collect();
        assert_eq!(localities, vec![CallerLocality::Elsewhere; 3]);
    }

    #[test]
    fn a_secret_from_elsewhere_is_refused_naming_it_and_where_to_type_it() {
        // Given a LAN caller
        let metadata = http_from("192.168.1.20:51234", false);

        // When it sends a vault passphrase
        let refused = require_this_machine(&metadata, "a credential vault passphrase")
            .map_err(|status| (status.code, status.message));

        // Then it is refused, saying what and where it can be typed
        assert_eq!(
            refused,
            Err((
                Code::PermissionDenied,
                "a credential vault passphrase is accepted only on this daemon's machine: type it in \
                 Tddy Desktop, or in the dashboard opened at localhost on the daemon's host"
                    .to_string()
            ))
        );
    }

    #[test]
    fn a_secret_from_this_machine_is_accepted() {
        // Given a loopback caller
        let metadata = http_from("127.0.0.1:51234", false);

        // When / Then
        assert_eq!(
            require_this_machine(&metadata, "a credential vault passphrase")
                .map_err(|status| status.code),
            Ok(())
        );
    }
}
