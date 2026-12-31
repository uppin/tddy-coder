//! The add-project and create-project clones' SSH key, settled before the clone runs
//! (`#key-unlock` 5/7).

use std::collections::BTreeMap;

use tddy_git_api::api::batch_mode_ssh_command;
use tddy_rpc::Status;

use super::ProjectRpcHandler;

impl ProjectRpcHandler {
    /// Settles the SSH key the clone of `git_url` needs before the clone runs, asking the caller
    /// with the at-start wait (`#key-unlock` 5/7), and answers the environment the settled clone
    /// runs with: `GIT_SSH_COMMAND` in batch mode — the configured `git.ssh_command`'s options
    /// kept — and no terminal prompt. Empty for a remote not reached over SSH, and on a host with
    /// no gate installed: the clone runs as it always has.
    pub(super) async fn settle_the_clone_key(
        &self,
        github_user: &str,
        os_user: &str,
        git_url: &str,
    ) -> Result<BTreeMap<String, String>, Status> {
        let Some(destination) = tddy_ssh_key_api::api::SshDestination::of_git_url(git_url) else {
            return Ok(BTreeMap::new());
        };
        let Some(gate) = self.git_key_gate.as_ref() else {
            return Ok(BTreeMap::new());
        };
        gate.settle(
            os_user,
            &destination,
            tddy_worktree_service_api::api::git_key_gate::KeyAsking::Caller {
                operator: github_user.to_string(),
                session_id: None,
                operation: tddy_ssh_key_api::api::KeyOperation::AddProject,
                wait: tddy_ssh_key_api::api::PromptWait::AtStart,
            },
        )
        .await
        .map_err(Status::failed_precondition)?;
        let mut env = BTreeMap::new();
        env.insert(
            "GIT_SSH_COMMAND".to_string(),
            batch_mode_ssh_command(
                self.config
                    .git
                    .as_ref()
                    .and_then(|git| git.ssh_command.as_deref()),
            ),
        );
        env.insert("GIT_TERMINAL_PROMPT".to_string(), "0".to_string());
        Ok(env)
    }
}
