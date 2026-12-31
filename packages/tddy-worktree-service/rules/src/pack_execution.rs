//! Where the pack verbs of a served repository run.

use std::path::PathBuf;

/// Where a Serve spawn runs pack verbs. Local is today's `main_repo_path`. Remote streams the
/// verb through the remote-shell port (`tddy_remote_shell_api::api::RemoteShell`, its ssh
/// transport) — the worktree service cannot take `tddy_tool_engine::Shell` because that crate
/// already depends on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackExecution {
    Local {
        repo_path: PathBuf,
    },
    Remote {
        ssh_config_host: String,
        remote_repo_path: String,
    },
}

/// Empty `ssh_config_host` is LocalShell. A set alias packs on the SSH target, never locally.
pub fn pack_execution_for_session(
    local_repo: PathBuf,
    ssh_config_host: &str,
    remote_repo_path: &str,
) -> PackExecution {
    if ssh_config_host.is_empty() {
        PackExecution::Local {
            repo_path: local_repo,
        }
    } else {
        PackExecution::Remote {
            ssh_config_host: ssh_config_host.to_string(),
            remote_repo_path: remote_repo_path.to_string(),
        }
    }
}
