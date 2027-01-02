//! The host's own GitHub CLI as a port: who it is logged in as, and its token. Running `gh` is the
//! implementation's (`tddy_host_service::github_cli`).

use std::sync::Arc;

/// The GitHub user `gh` is logged in as, for one host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhUser {
    pub login: String,
    /// GitHub's immutable user id — the half of the noreply address a renamed login cannot change.
    pub id: u64,
}

/// Why `gh` gave no answer. Each names what the person would do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GithubCliRefusal {
    /// No `gh` executable on this host.
    NotInstalled,
    /// `gh` is installed and is not logged in to `hostname` as `os_user`.
    NotLoggedIn { hostname: String, os_user: String },
    /// `gh` could not be run, timed out, or answered something this code does not recognise.
    Failed(String),
}

impl std::fmt::Display for GithubCliRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInstalled => f.write_str(
                "the GitHub CLI (gh) is not installed on this host; install it and run `gh auth login`",
            ),
            Self::NotLoggedIn { hostname, os_user } => write!(
                f,
                "gh is not logged in to {hostname} as OS user {os_user}; run `gh auth login --hostname {hostname}` as {os_user}"
            ),
            Self::Failed(reason) => write!(f, "gh could not answer: {reason}"),
        }
    }
}

/// The host's `gh`, asked as an OS user.
pub trait HostGithubCli: Send + Sync {
    /// Who `gh` says it is logged in as on `hostname`, asked as `os_user`.
    fn logged_in_user(&self, os_user: &str, hostname: &str) -> Result<GhUser, GithubCliRefusal>;
    /// The token of that login.
    fn auth_token(&self, os_user: &str, hostname: &str) -> Result<String, GithubCliRefusal>;
    /// `gh api -i <path>` asked as `os_user`, with `If-None-Match: <etag>` when given: the status
    /// line, headers and body as `gh` printed them, and its exit code.
    fn api_with_headers(
        &self,
        os_user: &str,
        hostname: &str,
        path: &str,
        if_none_match: Option<&str>,
    ) -> Result<(String, i32), GithubCliRefusal>;
}

/// A shared `gh` is a `gh`.
impl<T: HostGithubCli + ?Sized> HostGithubCli for Arc<T> {
    fn logged_in_user(&self, os_user: &str, hostname: &str) -> Result<GhUser, GithubCliRefusal> {
        (**self).logged_in_user(os_user, hostname)
    }

    fn auth_token(&self, os_user: &str, hostname: &str) -> Result<String, GithubCliRefusal> {
        (**self).auth_token(os_user, hostname)
    }

    fn api_with_headers(
        &self,
        os_user: &str,
        hostname: &str,
        path: &str,
        if_none_match: Option<&str>,
    ) -> Result<(String, i32), GithubCliRefusal> {
        (**self).api_with_headers(os_user, hostname, path, if_none_match)
    }
}
