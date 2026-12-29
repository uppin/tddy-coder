//! The login-admission seam: what a daemon is asked about every completed GitHub sign-in, before
//! anything is retained or minted. The auth service that asks it stays in `tddy-github`.

use tddy_rpc::{RequestTransport, Status};

/// Whether this daemon admits a login GitHub has just vouched for.
///
/// Asked once per completed sign-in, whichever flow completed it, after GitHub has confirmed who
/// the user is and before anything is retained or minted. The auth service knows nothing about
/// the daemon's `users:` map; this is the narrow seam through which the daemon that does may act
/// on a login — enrol it, admit it, or refuse it — before a session exists for it. A refusal fails
/// the login with the returned status, and nothing is retained for it.
///
/// `transport` is how the completing call reached this daemon, as the host that received it
/// stamped it — never anything the caller wrote — so an admission may act differently for the
/// person at the machine than for a caller in a LiveKit room or on a socket.
pub trait LoginAdmission: Send + Sync {
    fn admit(&self, github_login: &str, transport: RequestTransport) -> Result<(), Status>;
}

/// The provider a GitHub login's access token is filed under in the credential vault.
pub const GITHUB_PROVIDER: &str = "github";
