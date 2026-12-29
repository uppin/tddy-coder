//! Who a Telegram-started session commits as, when its project acts as an account.
//!
//! A Telegram start has no signed-in web session, so a vault account cannot be resolved and
//! only a **Local gh** project carries an identity here: the host's own `gh` login, asked as
//! the session's OS user. The resolution used to name `tddy-agent-launch`'s session account
//! access (through the `tddy-session-lifecycle` facade); it is a port here instead,
//! implemented by `tddy-daemon`'s wiring over that access, and the chat is told when a
//! project's account cannot act (see the control plane's own notice rule).

use tddy_projects_api::api::ProjectData;

/// The commit identity a Telegram start of a project carries.
pub trait SessionIdentityPort: Send + Sync {
    /// The `GIT_*` environment pairs (and the GitHub source stamp) of the host's `gh` login
    /// for a Local gh `project`, asked as `os_user`. Empty when `gh` cannot answer, so the
    /// checkout's own identity stays in force; the source is still named by the
    /// implementation when it can be, exactly as the session account access names it.
    fn local_gh_git_environment(
        &self,
        project: &ProjectData,
        os_user: &str,
    ) -> Vec<(String, String)>;
}

/// An identity that resolves nothing: every start keeps the checkout's own commit identity.
/// What a workflow spawn built without the daemon's account access — every test fixture
/// that does not inject one — is given.
pub struct NoSessionIdentity;

impl SessionIdentityPort for NoSessionIdentity {
    fn local_gh_git_environment(
        &self,
        _project: &ProjectData,
        _os_user: &str,
    ) -> Vec<(String, String)> {
        Vec::new()
    }
}
