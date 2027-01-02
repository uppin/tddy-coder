//! The `gh` on the `PATH` a spawned child runs with, run as this daemon forks it: what a session's
//! account access asks. It is the daemon's to build and attach
//! ([`RpcHandlers::attach_forked_gh`](crate::RpcHandlers::attach_forked_gh)); these handlers build
//! none, and with none attached every question is refused by name.

use std::sync::{Arc, OnceLock};

use tddy_host_service_api::api::github_cli::{GhUser, GithubCliRefusal, HostGithubCli};

/// The late-bound slot the daemon's forked `gh` is attached to.
pub(crate) type ForkedGhSlot = Arc<OnceLock<Arc<dyn HostGithubCli>>>;

/// The `gh` attached to `slot`, or one that refuses every question of a daemon given none.
pub(crate) fn attached(slot: &ForkedGhSlot) -> Arc<dyn HostGithubCli> {
    slot.get().cloned().unwrap_or_else(|| Arc::new(NoForkedGh))
}

/// The `gh` of a daemon that was given none.
struct NoForkedGh;

fn not_attached() -> GithubCliRefusal {
    GithubCliRefusal::Failed("this daemon was given no gh for its sessions' accounts".to_string())
}

impl HostGithubCli for NoForkedGh {
    fn logged_in_user(&self, _os_user: &str, _hostname: &str) -> Result<GhUser, GithubCliRefusal> {
        Err(not_attached())
    }

    fn auth_token(&self, _os_user: &str, _hostname: &str) -> Result<String, GithubCliRefusal> {
        Err(not_attached())
    }

    fn api_with_headers(
        &self,
        _os_user: &str,
        _hostname: &str,
        _path: &str,
        _if_none_match: Option<&str>,
    ) -> Result<(String, i32), GithubCliRefusal> {
        Err(not_attached())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_no_gh_attached_a_login_is_refused_by_name() {
        // Given a slot no daemon attached a gh to
        let slot = ForkedGhSlot::default();

        // When who is logged in is asked of it
        let refused = attached(&slot).logged_in_user("dev", "github.com");

        // Then the refusal names the missing gh
        assert_eq!(
            refused,
            Err(GithubCliRefusal::Failed(
                "this daemon was given no gh for its sessions' accounts".to_string()
            ))
        );
    }
}
