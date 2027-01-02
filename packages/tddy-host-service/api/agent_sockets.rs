//! The lookup of an OS user's ssh-agent socket, as a port. The live lookup is the implementation's
//! (`tddy_host_service::ssh_agent`).

use std::path::PathBuf;

/// Where a given OS user's agent socket lives.
///
/// A seam, because this is the hard part and the part a test must be able to control.
/// `SSH_AUTH_SOCK` is per-user and per-login-session, and
/// `tddy_spawn::spawn_as_user::run_capture_as_user` *constructs* a child environment rather than inheriting a
/// login session's — so the daemon does not simply have the value to hand.
///
/// ⚠ Under a supervisor the daemon usually cannot reach another user's socket — not because of the
/// spawn policy's env allowlist (`resolve_env` gates a *session the daemon asks to spawn*, and a
/// declared managed service is started with `EnvironmentBase::Inherited`), but because `./install`
/// runs the daemon as an unprivileged service account and `/run/user/<uid>` is `0700`. The honest
/// report there is the permission error, never a fabricated empty key list. See
/// `packages/tddy-host-service/docs/host-tooling-probe.md` § *Reaching the socket on a supervised host*.
pub trait AgentSocketResolver: Send + Sync {
    /// The agent socket for `os_user`, or `Ok(None)` when the lookup succeeded and named none.
    ///
    /// `Err` is for a lookup that could not be *made* — a passwd database that did not answer, say.
    /// It is a separate answer from `Ok(None)` because it is separate evidence: "I looked and this
    /// user has no agent" sends an operator to start one, while "I could not look" sends them to
    /// their directory service. Collapsing the two would report a failure as a negative finding.
    fn socket_for(&self, os_user: &str) -> Result<Option<PathBuf>, String>;
}
