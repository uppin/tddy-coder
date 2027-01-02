//! What the terminal tools need from their host.

use async_trait::async_trait;
use tddy_task_terminal::TextGrid;
use tddy_worktree_service_rules::session_target::SessionTarget;

use crate::api::project_home::ProjectHomePort;

/// What the tool needs from the daemon beyond the target resolver: the screen of a session's main
/// terminal on this host.
#[async_trait]
pub trait ProjectHomeTerminalPort: ProjectHomePort {
    /// The visible text of `target`'s main terminal. An error names why there is none: the session
    /// has no live terminal, or the terminal's size is not yet known.
    async fn read_terminal(&self, target: &SessionTarget) -> anyhow::Result<TextGrid>;

    /// Take the control lease of `target`'s terminals for `screen_id`, stealing it from whoever
    /// holds it, and keep the issued token on this host on behalf of the calling home session. The
    /// token is never returned. An error names why it could not be taken.
    ///
    /// `#home-inbox` 5/8.
    async fn claim_terminal(&self, target: &SessionTarget, screen_id: &str) -> Result<(), String>;

    /// Write `bytes` to `target`'s main terminal, provided `screen_id`'s token is the session's
    /// current lease. The lease is verified explicitly, also for a jailed terminal whose own input
    /// path does not check it. An error names why nothing was written, and the current holder when
    /// that is why.
    ///
    /// `#home-inbox` 5/8.
    async fn send_keys(
        &self,
        target: &SessionTarget,
        screen_id: &str,
        bytes: Vec<u8>,
    ) -> Result<(), String>;

    /// Give back `target`'s terminal lease that `screen_id` holds, forgetting its token. An error
    /// names why nothing was released: this session never claimed it, or another screen holds it
    /// now (`#orchestra` 7/9).
    ///
    /// The default refuses, so a port that holds no claims need not name it.
    async fn release_terminal(
        &self,
        target: &SessionTarget,
        screen_id: &str,
    ) -> Result<(), String> {
        let _ = (target, screen_id);
        Err("this host holds no terminal claims".to_string())
    }
}
