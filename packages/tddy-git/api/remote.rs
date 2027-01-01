//! Pure rules of a git operation that contacts a remote: the ssh command it runs with, and how long
//! a cut on a target may take.

use std::time::Duration;

use tddy_git_contract::REMOTE_GIT_TRANSFER_DEADLINE;

/// The `GIT_SSH_COMMAND` a daemon-run git operation runs with once its key is settled
/// (`#key-unlock` 5/7): `configured` — `daemon.yaml`'s `git.ssh_command` — or `ssh`, with
/// `-o BatchMode=yes`, so a key that is still not usable fails at once instead of prompting.
#[must_use]
pub fn batch_mode_ssh_command(configured: Option<&str>) -> String {
    match configured {
        Some(command) => {
            let command = command.trim();
            format!("{command} -o BatchMode=yes")
        }
        None => "ssh -o BatchMode=yes".to_string(),
    }
}

/// How long a cut on a target may be given as a whole: `start_budget`, the caller's own bound, but
/// never less than [`REMOTE_GIT_TRANSFER_DEADLINE`], which its clone and its fetch each run under —
/// a shorter wrap would cut the transfer short.
#[must_use]
pub fn remote_worktree_setup_budget(start_budget: Duration) -> Duration {
    start_budget.max(REMOTE_GIT_TRANSFER_DEADLINE)
}
