//! The hook-log follower of a target session, started wherever that session's main is attached
//! again — the startup pass, a client's first stream, a vault opened after startup.
//!
//! A target session's agent reports its hooks and its `tddy-tools send` messages by appending to a
//! log on its target; only this follower carries them to the daemon. Before 2027-01-01 it was
//! restarted by the startup pass alone: a session the startup pass left (its owner's vault still
//! locked) and a client's stream attached later had its terminal back and no follower, and every
//! message it sent was accepted on the target and never delivered, silently. A follower that
//! cannot be started is now told as a `hook_relay` notification of the session.

use std::path::Path;
use std::sync::Arc;

use tddy_agent_launch::remote_hook_follower::HookRelayHealth;
use tddy_agent_launch::tab_target_shell::TabTargetShell;
use tddy_core::read_session_metadata_on;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Whether a follower reads `session_id`'s hook log on its target now: when none does,
    /// nothing the session's agent reports or sends reaches this daemon.
    #[must_use]
    pub fn follows_target_hook_log(&self, session_id: &str) -> bool {
        self.registries
            .remote_hook_followers
            .has_hook_follower(session_id)
    }

    /// Follow `session_id`'s hook log on its target, unless a follower already reads it: a
    /// restarted daemon's followers died with it, and the exit of a client whose target could not
    /// be asked stops them. The follower reads on from the offset persisted in the session's
    /// directory, so no hook is lost; what was written meanwhile is caught up as a backlog. A
    /// session with no target has no hook log and nothing is done; a target session whose follower
    /// cannot be started is told as [`HookRelayHealth::NotFollowed`].
    pub(crate) async fn follow_target_hook_log(
        &self,
        session_id: &str,
        session_dir: &Path,
        shells: &Arc<dyn TabTargetShell>,
    ) {
        let Ok(metadata) = read_session_metadata_on(&*self.fs, session_dir) else {
            return;
        };
        if metadata.target.is_none() {
            return;
        }
        if self
            .registries
            .remote_hook_followers
            .has_hook_follower(session_id)
        {
            return;
        }
        let owner = metadata
            .owner_subject
            .as_deref()
            .map(str::trim)
            .filter(|owner| !owner.is_empty());
        let os_user = owner
            .and_then(|owner| self.config.users.os_user_for_github(owner))
            .or_else(|| owner.map(str::to_string))
            .unwrap_or_default();
        let started = match (
            metadata
                .hook_token
                .as_deref()
                .filter(|token| !token.is_empty()),
            owner,
        ) {
            (None, _) => Err("its record holds no hook token".to_string()),
            (_, None) => Err("its record names no owner to reach its target as".to_string()),
            (Some(token), Some(owner)) => shells
                .target_of(session_dir, owner)
                .map(|target| (token, target))
                .map_err(|status| {
                    format!("its target could not be resolved: {}", status.message())
                }),
        };
        let (token, target) = match started {
            Ok(started) => started,
            Err(reason) => {
                log::warn!("session {session_id}: its hook log is not followed: {reason}");
                if let Err(error) = self
                    .publish_hook_relay_health(
                        session_id,
                        &os_user,
                        &HookRelayHealth::NotFollowed { reason },
                    )
                    .await
                {
                    log::warn!(
                        "session {session_id}: the unfollowed hook log was not told: {error}"
                    );
                }
                return;
            }
        };
        let answer_wait_secs = self
            .launch_coding_agents()
            .agents()
            .for_session_type(metadata.session_type.as_deref().unwrap_or_default())
            .map(|spec| spec.answer_wait_secs())
            .unwrap_or(tddy_coding_agent_specs::DEFAULT_ANSWER_WAIT_SECS);
        let delivery = Arc::new(
            crate::connection_service::svc_activity_ports::hook_delivery::ActivityHookDelivery {
                host: self.clone(),
            },
        )
            as Arc<dyn tddy_agent_launch::remote_hook_follower::HookReportDelivery>;
        let sink = tddy_agent_launch::remote_hook_follower::ActivityHookSink::new(
            delivery, session_id, token, &os_user,
        )
        .answering_through(
            Arc::clone(&target.shell),
            &target.worktree,
            answer_wait_secs,
        );
        let log = tddy_core::remote_hook_log_in(&target.worktree);
        let follower = tddy_agent_launch::remote_hook_follower::RemoteHookFollower::start_resuming(
            Arc::clone(&target.shell),
            &log,
            token,
            Arc::new(sink),
            tddy_agent_launch::transcript_follower::hook_log_offset(&self.fs, session_dir),
        );
        self.registries.remote_hook_followers.insert(
            session_id,
            follower,
            target.shell,
            target.worktree,
        );
    }
}
