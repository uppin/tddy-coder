//! The work queue's target ports over a session's remote shell and hook-log follower.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tddy_agent_launch::remote_hook_follower::HookFeed;
use tddy_changeset_api::api::target_item_state::TARGET_STATE_FILE;
use tddy_remote_shell::{ExecRequest, RemoteShell};
use tddy_work_queue_api::api::state_sync::{FollowerProgress, TargetFiles};

/// The bound on one read of the target, connecting included: a read that cannot answer in this
/// time is a failed read, never a wait.
pub const READ_DEADLINE: Duration = Duration::from_secs(10);

/// What the state-file read exits with when the target has written none.
const NO_STATE_FILE: i32 = 44;

/// The most bytes of the state file one read takes. A longer file is cut and so does not parse:
/// refused loudly by the reader, never half applied.
const MAX_STATE_FILE_BYTES: usize = 65_536;

/// [`TargetFiles`] over the shell a session's hook log is followed through: each read is one
/// command, bounded by [`READ_DEADLINE`]. Never the follower's stream.
pub struct RemoteShellTargetFiles {
    shell: Arc<dyn RemoteShell>,
    state_file: PathBuf,
    hook_log: String,
}

impl RemoteShellTargetFiles {
    /// The reads of `feed`'s target: the item-state file in its worktree, and its hook log.
    pub fn new(feed: &HookFeed) -> Self {
        Self {
            shell: Arc::clone(&feed.shell),
            state_file: feed.worktree.join(TARGET_STATE_FILE),
            hook_log: feed.log_path.clone(),
        }
    }

    async fn run(&self, command: String) -> Result<tddy_remote_shell::ExecOutput, String> {
        self.shell
            .exec(ExecRequest::new(command).within(READ_DEADLINE))
            .await
            .map_err(|error| error.to_string())
    }
}

#[async_trait]
impl TargetFiles for RemoteShellTargetFiles {
    async fn read_state_file(&self) -> Result<Option<String>, String> {
        let path = single_quoted(&self.state_file.to_string_lossy());
        let output = self
            .run(format!(
                "if [ -e {path} ]; then head -c {MAX_STATE_FILE_BYTES} {path}; else exit {NO_STATE_FILE}; fi"
            ))
            .await?;
        match output.status {
            0 => String::from_utf8(output.stdout)
                .map(Some)
                .map_err(|_| format!("{TARGET_STATE_FILE} is not text")),
            NO_STATE_FILE => Ok(None),
            status => Err(exited(status, &output.stderr)),
        }
    }

    async fn hook_log_size(&self) -> Result<u64, String> {
        let path = single_quoted(&self.hook_log);
        let output = self.run(format!("wc -c < {path}")).await?;
        if output.status != 0 {
            return Err(exited(output.status, &output.stderr));
        }
        let printed = String::from_utf8_lossy(&output.stdout);
        printed
            .trim()
            .parse()
            .map_err(|_| format!("the hook log's size is not a number: {:?}", printed.trim()))
    }
}

/// `value` as one single-quoted argument of a POSIX shell command.
fn single_quoted(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn exited(status: i32, stderr: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    match stderr.trim().lines().last() {
        Some(last) => format!("exit status {status}: {}", last.trim()),
        None => format!("exit status {status}"),
    }
}

/// [`FollowerProgress`] of a registered hook follower: the bytes of the log it has delivered.
pub struct HookFeedProgress(pub HookFeed);

impl FollowerProgress for HookFeedProgress {
    fn offset(&self) -> u64 {
        self.0.delivered()
    }
}
