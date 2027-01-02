use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;

use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_host_service_api::api::peer_forwarding::PeerForwarding;

use std::path::Path;

use std::path::PathBuf;

use tddy_daemon_kernel::peer_forwarding::PeerRoute;

use tddy_rpc::Status;

use super::DaemonSessionHost;

/// Which agent a **session**'s context allow-list belongs to, read from what the daemon
/// persisted about it rather than from what the caller asked for.
///
/// This is the authoritative answer, and the reason it exists is a widening the request field
/// would otherwise permit. `ReadContextFileRequest.agent` and `ContextManifestRequest.agent`
/// are caller-chosen and authorization is per OS user, not per session, so a caller holding a
/// valid token for one session could name another agent and be served its row. Trusting the
/// field makes the enforced bound the *union* of every spec row instead of the session's own.
///
/// Two persisted facts decide it, in this order:
///
/// 1. **A paired agent means the split path.** The codebase half of a split placement is
///    persisted as a `workspace` session — it runs no agent of its own — while the agent it
///    stands in for lives on another daemon. What is recorded here is the back-pointer to
///    that agent ([`paired_agent`](tddy_changeset_api::api::session_metadata::paired_agent),
///    written with the session precisely so it cannot be stamped on later). The caller resolves
///    [`SessionContextAgent::Paired`] to the split agent its registry offers; deriving it from
///    the pairing rather than from `req.agent` keeps the answer a property of what this daemon
///    wrote down.
/// 2. **Otherwise the session's own type**, which the caller resolves to the agent that declares
///    it (`CodingAgentRegistry::for_session_type`); a `workspace` session nobody is paired with
///    runs no agent and gets the shared base.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SessionContextAgent {
    /// The workspace half of a split placement: the agent lives on another daemon.
    Paired,
    /// The session's own recorded session type, or `None` for a session with no agent (the no-agent
    /// session type, or none recorded). The caller's registry names the agent that declares it.
    Own(Option<String>),
}

/// See [`SessionContextAgent`].
fn context_agent_for_session(
    meta: &tddy_changeset_api::api::session_metadata::SessionMetadata,
) -> SessionContextAgent {
    if tddy_changeset_api::api::session_metadata::paired_agent(meta).is_some() {
        return SessionContextAgent::Paired;
    }
    let session_type = meta.session_type.as_deref().unwrap_or_default().trim();
    SessionContextAgent::Own(
        Some(session_type)
            .filter(|session_type| {
                !session_type.is_empty() && !tddy_workflow::is_no_agent_session_type(session_type)
            })
            .map(str::to_string),
    )
}

impl DaemonSessionHost {
    pub(crate) fn resolve_os_user(&self, session_token: &str) -> Result<String, Status> {
        os_user_resolution::resolve_os_user(&self.config, &self.user_resolver, session_token)
    }

    /// [`PeerRouting::classify_daemon_route`](crate::peer_routing::PeerRouting::classify_daemon_route) against this host's roster.
    pub(crate) fn classify_daemon_route(
        &self,
        requested_daemon: &str,
    ) -> Result<PeerRoute, Status> {
        self.peer_routing.classify_daemon_route(requested_daemon)
    }

    /// [`PeerRouting::classify_addressed_daemon_route`](crate::peer_routing::PeerRouting::classify_addressed_daemon_route) against this host's roster.
    pub(crate) fn classify_addressed_daemon_route(
        &self,
        rpc_name: &str,
        requested_daemon: &str,
    ) -> Result<PeerRoute, Status> {
        self.peer_routing
            .classify_addressed_daemon_route(rpc_name, requested_daemon)
    }

    /// [`resolve_exec_tool_worktree`] over this host's configuration, token resolver and data root.
    pub(crate) fn resolve_exec_tool_worktree(
        &self,
        req: &ExecuteToolRequest,
    ) -> Result<(PathBuf, PathBuf), Status> {
        resolve_exec_tool_worktree(
            &*self.fs,
            &self.config,
            &self.user_resolver,
            &tddy_daemon_kernel::user_paths::OsUserDirs,
            &self.tddy_data_dir,
            req,
        )
    }

    /// The context allow-list a session is served — **its own row, not the one the request named**.
    ///
    /// The three context RPCs all carry an `agent` field, and it is advisory. Authorization on this
    /// path is per OS user rather than per session
    /// ([`authorize_exec_tool_caller`]), so a caller holding a valid token for one of its
    /// sessions can name any other session of the same user — and if the field decided the row, it
    /// could also name any row. A `codex` session asking as `cursor` would be served that
    /// checkout's `.claude/**`, `.cursor/**` and `.mcp.json`: the files that routinely carry API
    /// tokens in MCP `env` blocks, and exactly the gitignored ones the git-listing gate this reader
    /// replaces used to refuse. Trusting the field makes the enforced bound the union of every
    /// table row instead of the session's own.
    ///
    /// So the row comes from what this daemon persisted about the session
    /// ([`context_agent_for_session`]), which it has already read to resolve
    /// the worktree. A disagreement is logged at `debug` and the session's row wins: the field is
    /// still worth carrying, because "the agent host believed it was reading Cursor's list" is the
    /// first thing anyone debugging a missing `.cursor/` will want in the log.
    pub(crate) fn context_globs_for_session(
        &self,
        rpc_name: &str,
        sessions_base: &Path,
        session_id: &str,
        requested_agent: &str,
    ) -> Result<(Vec<String>, Vec<std::path::PathBuf>), Status> {
        let session_dir = unified_session_dir_path(sessions_base, session_id);
        let meta = tddy_core::read_session_metadata_on(&*self.fs, &session_dir).map_err(|e| {
            log::warn!("{rpc_name}: session {session_id} has no readable .session.yaml: {e}");
            Status::failed_precondition("session not found or .session.yaml missing")
        })?;
        let registry = self.coding_agents().agents_shared();
        // The agent whose spec row this session is served: its own type's agent, or — for the
        // workspace half of a split placement — the split agent this daemon's registry offers
        // (the one declaring `split_host`), never the caller's `requested_agent`.
        let agent_id: Option<String> = match context_agent_for_session(&meta) {
            SessionContextAgent::Own(session_type) => session_type
                .and_then(|session_type| registry.for_session_type(&session_type))
                .map(|spec| spec.id.clone()),
            SessionContextAgent::Paired => registry
                .all()
                .into_iter()
                .find(|spec| {
                    spec.agent
                        .capabilities
                        .contains(&tddy_coding_agent_specs::Capability::SplitHost)
                })
                .map(|spec| spec.id.clone()),
        };
        let agent_name = agent_id.as_deref().unwrap_or_default();
        if agent_name != requested_agent.trim() {
            log::debug!(
                "{rpc_name}: session {session_id} was asked for the {requested_agent:?} context \
                 allow-list; serving {agent_name:?}, the row its own persisted session_type names"
            );
        }
        let spec = agent_id.as_ref().and_then(|id| registry.get(id));
        Ok((
            tddy_workflow::context_globs(spec.map(|spec| spec.agent.context_globs.as_slice())),
            spec.map(|spec| spec.agent.instructions.files.clone())
                .unwrap_or_default(),
        ))
    }

    /// [`PeerRouting::common_room_slot`](crate::peer_routing::PeerRouting::common_room_slot) of this host.
    pub(crate) fn common_room_slot(
        &self,
        rpc_name: &str,
    ) -> Result<&tddy_daemon_kernel::peer_forwarding::CommonRoom, Status> {
        self.peer_routing.common_room_slot(rpc_name)
    }

    /// [`PeerRouting::rpc_served_by_peer`](crate::peer_routing::PeerRouting::rpc_served_by_peer) against this host's roster.
    pub(crate) async fn rpc_served_by_peer<Req, Resp>(
        &self,
        service: &'static str,
        rpc_name: &str,
        requested_daemon: &str,
        req: &Req,
    ) -> Result<Option<Resp>, Status>
    where
        Req: prost::Message,
        Resp: prost::Message + Default,
    {
        self.peer_routing
            .rpc_served_by_peer(service, rpc_name, requested_daemon, req)
            .await
    }

    /// [`PeerRouting::stream_served_by_peer`](crate::peer_routing::PeerRouting::stream_served_by_peer) against this host's roster.
    pub(crate) async fn stream_served_by_peer<Req, Frame>(
        &self,
        service: &'static str,
        rpc_name: &str,
        requested_daemon: &str,
        req: &Req,
    ) -> Result<Option<tokio::sync::mpsc::UnboundedReceiver<Result<Frame, Status>>>, Status>
    where
        Req: prost::Message,
        Frame: prost::Message + Default + Send + 'static,
    {
        self.peer_routing
            .stream_served_by_peer(service, rpc_name, requested_daemon, req)
            .await
    }
}

pub use os_user_resolution::*;
pub use tddy_daemon_kernel::os_user_resolution;

pub use tddy_session_agents::exec_tool_caller::authorize_exec_tool_caller;

pub use crate::connection_service::peer_session_answer::resolve_exec_tool_worktree;

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    /// A session record carrying only `session_type`, as its daemon persisted it.
    fn a_metadata(
        session_type: &str,
    ) -> tddy_changeset_api::api::session_metadata::SessionMetadata {
        serde_json::from_value(serde_json::json!({
            "session_id": "s1",
            "project_id": "p1",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "status": "running",
            "session_type": session_type,
        }))
        .expect("a session record deserializes")
    }

    #[test]
    fn an_opencode_session_is_served_its_spec_row() {
        // Given an OpenCode session and the row its spec declares (opencode.yaml's
        // `context_globs`, supplied here as the caller would read it from the registry)
        let meta = a_metadata("opencode-cli");
        let row: Vec<String> = ["AGENTS.md", "opencode.json", ".opencode/**"]
            .iter()
            .map(ToString::to_string)
            .collect();

        // When
        let agent = context_agent_for_session(&meta);
        let globs = tddy_workflow::context_globs(Some(&row));

        // Then
        assert_eq!(
            agent,
            SessionContextAgent::Own(Some("opencode-cli".to_string()))
        );
        for expected in ["AGENTS.md", "opencode.json", ".opencode/**"] {
            assert!(
                globs.contains(&expected.to_string()),
                "{expected} in {globs:?}"
            );
        }
    }

    /// A session's own type names its agent by stripping the `-cli` session-type suffix.
    #[test]
    fn a_sessions_own_type_names_its_agent() {
        // Given
        let meta = a_metadata("cursor-cli");

        // Then
        assert_eq!(
            context_agent_for_session(&meta),
            SessionContextAgent::Own(Some("cursor-cli".to_string()))
        );
    }

    #[test]
    fn cli_session_types_name_their_agents_and_workspace_names_none() {
        // Given
        let meta_for = a_metadata;

        // Then
        assert_eq!(
            context_agent_for_session(&meta_for("claude-cli")),
            SessionContextAgent::Own(Some("claude-cli".to_string()))
        );
        assert_eq!(
            context_agent_for_session(&meta_for("cursor-cli")),
            SessionContextAgent::Own(Some("cursor-cli".to_string()))
        );
        assert_eq!(
            context_agent_for_session(&meta_for("workspace")),
            SessionContextAgent::Own(None)
        );
    }
}
