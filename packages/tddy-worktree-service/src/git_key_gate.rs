//! The key a daemon-run git operation uses over SSH, settled before git runs (`#key-unlock` 5/7).
//!
//! `PushWorktree`, `PullWorktree` (its fetch), the add-project clone and the work-queue fetch run
//! git on the daemon host as the session's OS user. Before each one, the remote's SSH key is made
//! usable through a [`GitKeyGate`]: a locked key missing from the user's agent is asked for — of
//! the caller that started the operation, with the operation as context — and loaded for the
//! configured lifetime; then git runs in batch mode and asks nothing. With nobody to ask
//! ([`KeyAsking::Nobody`]) the operation fails readably, naming the key, the host and
//! `ssh-add <key>`, and raises no prompt.
//!
//! This crate owns the port only. The implementation over `tddy-ssh-key`'s loader is
//! `tddy-daemon-rpc`'s, because `tddy-spawn` (the OS-user shell) sits above this crate.

use std::path::Path;

use async_trait::async_trait;
use tddy_ssh_key::{KeyOperation, PromptWait, SshDestination};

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
    gate: &dyn GitKeyGate,
    worktree: &Path,
    remote: &str,
    os_user: &str,
    asking: KeyAsking,
) -> Result<(), WorktreeSyncError> {
    // TODO(daemon-git-key): implement
    let _ = (gate, worktree, remote, os_user, asking);
    todo!("daemon-git-key: settle_the_remote_key")
}
