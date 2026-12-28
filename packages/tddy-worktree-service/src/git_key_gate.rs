//! The key a daemon-run git operation uses over SSH, settled before git runs (`#key-unlock` 5/7).
//!
//! `PushWorktree`, `PullWorktree` (its fetch), the add-project clone and the work-queue fetch run
//! git on the daemon host as the session's OS user. Before each one, the remote's SSH key is made
//! usable through a [`GitKeyGate`]: a locked key missing from the user's agent is asked for — of
//! the caller that started the operation, with the operation as context — and loaded for the
//! configured lifetime; then git runs in batch mode and asks nothing. With nobody to ask
//! ([`KeyAsking::Nobody`]) the operation fails readably, naming the key and the host,
//! and raises no prompt.
//!
//! This crate owns the port only. The implementation over `tddy-ssh-key`'s loader is
//! `tddy-daemon-rpc`'s, because `tddy-spawn` (the OS-user shell) sits above this crate.

use std::path::Path;
use tddy_git_exec_contract::GitProgram;

use async_trait::async_trait;
use tddy_ssh_key_api::api::{KeyOperation, PromptWait, SshDestination};

use crate::worktree_sync::WorktreeSyncError;

/// Who may be asked for a locked key's passphrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAsking {
    /// The GitHub user whose call this is, about `session_id` (none for a host-level operation),
    /// for `operation`, waiting `wait`.
    Caller {
        operator: String,
        session_id: Option<String>,
        operation: KeyOperation,
        wait: PromptWait,
    },
    /// Nobody: the operation started without a caller who could answer.
    Nobody,
}

/// Makes the SSH key for a destination usable on the daemon host, as `os_user`.
#[async_trait]
pub trait GitKeyGate: Send + Sync {
    /// `Ok` once ssh to `destination` can authenticate without asking; `Err` with the refusal —
    /// the key, the host and the fix, never a secret.
    async fn settle(
        &self,
        os_user: &str,
        destination: &SshDestination,
        asking: KeyAsking,
    ) -> Result<(), String>;
}

/// Settle the key for `remote` of `worktree` through `gate`, as `os_user`. The destination is the
/// remote's configured URL (`remote.<name>.url`, before any `insteadOf` rewrite), with the options
/// of `daemon.yaml`'s `git.ssh_command`. A remote not reached over SSH settles at once.
pub async fn settle_the_remote_key(
    git: &GitProgram,
    gate: &dyn GitKeyGate,
    worktree: &Path,
    remote: &str,
    os_user: &str,
    asking: KeyAsking,
) -> Result<(), WorktreeSyncError> {
    let Some(destination) = the_remote_destination(git, worktree, remote)? else {
        // Not reached over SSH — no key is involved, and nobody is asked.
        return Ok(());
    };
    gate.settle(os_user, &destination, asking)
        .await
        .map_err(WorktreeSyncError)
}

/// Where `remote` of `worktree` is reached over SSH, from its configured URL (`remote.<name>.url`,
/// before any `insteadOf` rewrite), with the options the URL itself carries (its port as `-p`).
/// `None` for a remote that has no URL — nothing git could reach over SSH — and for one reached
/// over another transport.
fn the_remote_destination(
    git: &GitProgram,
    worktree: &Path,
    remote: &str,
) -> Result<Option<SshDestination>, WorktreeSyncError> {
    let url = crate::worktree_sync::git_stdout(
        git,
        worktree,
        &["config", "--get", &format!("remote.{remote}.url")],
    )
    .ok()
    .map(|url| url.trim().to_string())
    .filter(|url| !url.is_empty());
    Ok(url.as_deref().and_then(SshDestination::of_git_url))
}
