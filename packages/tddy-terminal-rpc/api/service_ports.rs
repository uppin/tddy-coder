//! The host ports `terminal_session.TerminalSessionService` is served over: the identity resolvers,
//! the terminal roster, the tmux host, the main re-attach and the recorded history, gathered in
//! [`TerminalSessionPorts`], and [`TerminalServing`], which serves them.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::Status;
use tddy_task_terminal::CaptureRecording;
use tddy_terminal_rpc_interface::proto::terminal_session::LaunchNode;

use super::{
    TerminalControl, TerminalDescriptor, TerminalLaunch, TerminalSessionStore, TmuxListing,
    TmuxSession,
};

/// Default size of the "current last frame" sent on reconnect — roughly a few screens of output,
/// large enough to show the user what is on screen now without dumping the whole ring.
pub const DEFAULT_INITIAL_FRAME_BYTES: usize = 8 * 1024;

/// The default has to be a real budget, and it is the one every transport that does not pick its
/// own opens with. Zero would make every open emit an empty anchor and replay nothing, so a
/// reconnecting client would repaint from a blank screen; a megabyte or more would make the first
/// frame of a long-lived terminal exceed a transport's per-message limit, which is the regression
/// the per-frame chunking exists to prevent. Checked at compile time because a default nobody
/// passes has no test that would notice.
const _: () = assert!(
    DEFAULT_INITIAL_FRAME_BYTES > 0 && DEFAULT_INITIAL_FRAME_BYTES < 1024 * 1024,
    "the default initial frame budget must be a nonzero fraction of a transport message"
);

/// Resolves a session token to the identity it authenticates, or `None` when the token is unknown
/// or expired (`UNAUTHENTICATED`).
pub type GithubUserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Maps an authenticated identity to the OS user this host runs its terminals as, or `None` when
/// the identity has no mapping (`PERMISSION_DENIED` — only an operator can fix that, which is why
/// it is a different refusal from an unknown token).
pub type OsUserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The tmux sessions a host can attach a terminal to.
#[async_trait]
pub trait TmuxHost: Send + Sync {
    /// The sessions on `os_user`'s tmux server: empty when no server runs, `FAILED_PRECONDITION`
    /// when the host has no tmux.
    async fn list(&self, os_user: &str) -> Result<Vec<TmuxSession>, Status>;

    /// The sessions a tmux tab of `listing.session_id` can attach to: the host's, by default; a
    /// daemon whose session runs on a target lists the target's (`#target-tmux` 2/2).
    async fn list_for_session(
        &self,
        listing: &TmuxListing<'_>,
    ) -> Result<Vec<TmuxSession>, Status> {
        self.list(listing.os_user).await
    }
}

/// The terminals a host runs for a session: start one, stop one, list them.
///
/// A port because every step needs host state the service has none of — which worktree the session
/// checked out and which task registry owns the child. Which *shell* to run is not among them: the
/// serving subsystem answers that, so a host cannot start a terminal in a shell the target user does
/// not have.
#[async_trait]
pub trait TerminalRoster: Send + Sync {
    /// Start the terminal `launch` describes for `session_id`, and return its fresh id (never
    /// [`MAIN_TERMINAL_ID`](super::MAIN_TERMINAL_ID)).
    async fn start(&self, session_id: &str, launch: &TerminalLaunch) -> Result<String, Status>;

    /// Stop a started terminal. `false` when the session has no such terminal. The caller has
    /// already refused [`MAIN_TERMINAL_ID`](super::MAIN_TERMINAL_ID), which is not stoppable through
    /// this surface.
    async fn stop(&self, session_id: &str, terminal_id: &str) -> bool;

    /// Stop a started terminal on behalf of `subject`, the GitHub user the request's token resolves
    /// to: whose credentials reach a target, where a tab's tmux session is ended with it
    /// (`#target-tmux` 2/2). By default, [`Self::stop`].
    async fn stop_as(&self, session_id: &str, terminal_id: &str, subject: &str) -> bool {
        let _ = subject;
        self.stop(session_id, terminal_id).await
    }

    /// Every running terminal of `session_id`, including
    /// [`MAIN_TERMINAL_ID`](super::MAIN_TERMINAL_ID).
    async fn list(&self, session_id: &str) -> Vec<TerminalDescriptor>;

    /// The launch chain each of `session_id`'s terminals was started through, by terminal id,
    /// outermost first — what the session's tab roster records. A host that keeps no roster answers
    /// none, and a terminal with no recorded chain is listed with an empty one.
    async fn launch_chains(
        &self,
        _session_id: &str,
    ) -> Result<std::collections::HashMap<String, Vec<LaunchNode>>, Status> {
        Ok(std::collections::HashMap::new())
    }
}

/// Brings a session's `main` terminal back when the host has none registered but its agent still
/// runs — a tmux-run agent that outlived its client or its daemon (`#tmux-agent` 2/3).
///
/// Consulted by the stream, history and input handlers for the `main` terminal **only** when
/// [`TerminalSessionPorts::terminals`] has no running one; the handler then asks the store again.
#[async_trait]
pub trait MainReattach: Send + Sync {
    /// Re-attach `session_id`'s main terminal on behalf of `os_user` (the requester's OS user, as
    /// the service resolved it from the token). `true` when a main terminal is registered now;
    /// `false` when the session's agent is not running, or the host has nothing to re-attach.
    /// Single-flight per session: concurrent first accesses attach one client.
    async fn reattach_main(&self, os_user: &str, session_id: &str) -> bool;
}

/// The recorded history of a terminal that is not running, as its host kept it.
#[async_trait]
pub trait RecordedTerminalHistory: Send + Sync {
    /// The recording of `terminal_id` in `session_id`, read on behalf of `os_user`, or `None` when
    /// this host recorded nothing for it.
    async fn recorded(
        &self,
        os_user: &str,
        session_id: &str,
        terminal_id: &str,
    ) -> Option<CaptureRecording>;
}

/// Everything the nine handlers need from the host they run on.
///
/// A struct rather than six positional parameters: two of them are resolvers of the same shape
/// (`&str -> Option<String>`) that a call site could silently swap for each other, which would
/// answer every request with the wrong refusal.
pub struct TerminalSessionPorts {
    /// Session token to the identity it authenticates.
    pub github_users: GithubUserResolver,
    /// Authenticated identity to the OS user this host impersonates for it.
    pub os_users: OsUserResolver,
    /// Resolves `(session_id, terminal_id)` to the live terminal the streaming methods attach to.
    pub terminals: Arc<dyn TerminalSessionStore>,
    /// The session's control lease.
    pub control: Arc<dyn TerminalControl>,
    /// The session's running terminals.
    pub roster: Arc<dyn TerminalRoster>,
    /// The history of a terminal that is no longer running — `GetTerminalHistory` reads it only when
    /// [`Self::terminals`] has no running terminal by that id.
    pub recorded_history: Arc<dyn RecordedTerminalHistory>,
    /// Brings the `main` terminal back when [`Self::terminals`] has none running.
    pub main_reattach: Arc<dyn MainReattach>,
    /// The tmux sessions `ListTmuxSessions` answers with.
    pub tmux: Arc<dyn TmuxHost>,
    /// The per-frame replay budget: how many bytes of retained output one open frame may carry.
    ///
    /// Injected because it is a *transport* limit — the largest message the host's gRPC / LiveKit
    /// link accepts — rather than a property of the capture ring. Hosts that have no reason to
    /// choose pass [`DEFAULT_INITIAL_FRAME_BYTES`].
    pub initial_frame_bytes: usize,
}

/// Serves `terminal_session.TerminalSessionService` over what one host answers.
pub trait TerminalServing: Send + Sync {
    /// The entry a host registers.
    fn entry(&self, ports: TerminalSessionPorts) -> tddy_rpc::ServiceEntry;
}
