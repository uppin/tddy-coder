//! A Local gh session's credential: the daemon reads the host's `gh` login for its own operations,
//! and never hands the token to the session.

use tddy_accounts_records::local_gh::github_hostname_of;
use tddy_host_service_api::api::github_cli::HostGithubCli;

/// The token of the host's `gh` login, asked as `os_user` about the GitHub host `git_url` names —
/// for an operation the daemon performs itself on behalf of a Local gh session (re-pointing a
/// planned PR). `Err` carries the reason there is none, in `gh`'s or the resolver's own words.
pub fn local_gh_github_token(
    github_cli: &dyn HostGithubCli,
    os_user: &str,
    git_url: &str,
) -> Result<String, String> {
    let hostname = github_hostname_of(git_url).map_err(|e| e.to_string())?;
    github_cli
        .auth_token(os_user, &hostname)
        .map_err(|refusal| refusal.to_string())
}

/// The `github-token` answer of a Local gh session's host: a refusal. The token is `gh`'s, read by
/// the process that needs it, as the session's OS user; it never crosses the session's socket.
pub(super) struct LocalGhCredential;

#[async_trait::async_trait]
impl tddy_core::toolcall::GithubCredentialHandler for LocalGhCredential {
    async fn github_token(&self) -> Result<String, String> {
        Err(
            "this session's project uses local gh: its GitHub token is read from the host's gh \
             login by the process that needs it, and is never handed out by the session host"
                .to_string(),
        )
    }
}
