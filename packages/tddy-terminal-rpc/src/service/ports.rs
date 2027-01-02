//! What a host that has none of a port's behaviour hands [`super::TerminalSessionServiceImpl`]:
//! [`NoTmux`] and [`NoMainReattach`]. The ports themselves are the interface's
//! ([`crate::api`]), re-exported here and from [`crate::service`], so their paths are unchanged.

use async_trait::async_trait;
use tddy_rpc::Status;

pub use crate::api::{
    ControlChange, ControlClaim, GithubUserResolver, MainReattach, OsUserResolver,
    TerminalDescriptor, TerminalKind, TerminalLaunch, TerminalRoster, TerminalSessionPorts,
    TmuxHost, TmuxListing, TmuxSession, SANDBOX_WRAPPER_KIND, TARGET_WRAPPER_KIND, TMUX_KIND,
    TMUX_NEW_KIND, TMUX_WRAPPER_KIND,
};

/// A host that offers no tmux: every listing is refused.
pub struct NoTmux;

#[async_trait]
impl TmuxHost for NoTmux {
    async fn list(&self, _os_user: &str) -> Result<Vec<TmuxSession>, Status> {
        Err(Status::failed_precondition(
            "this session's terminals run bash only; tmux is not offered here",
        ))
    }
}

/// A host whose main terminals end with their process: nothing is ever re-attached.
pub struct NoMainReattach;

#[async_trait]
impl MainReattach for NoMainReattach {
    async fn reattach_main(&self, _os_user: &str, _session_id: &str) -> bool {
        false
    }
}
