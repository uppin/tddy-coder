//! A new agent tab and the pieces of its launch chain every start and restore shares: the argv a tab
//! runs, the `agent` node it records, and whether a resume can name its conversation.

use std::path::Path;

use tddy_coding_agent_specs::slots::conversation::ConversationSlot;
use tddy_coding_agent_specs::{CodingAgentSpec, SpecError};
use tddy_core::tab_roster::LaunchNode;
use tddy_rpc::Status;

use super::plan::RESUMABLE_PROPERTY;
use crate::cli_agent_steps::conversation::{
    session_user_shell, start_conversation, ConversationStart,
};
use crate::spec_launch::HostCodingAgents;
use tddy_remote_shell::RemoteShell;

/// The argv of an agent tab of `spec` holding `conversation_id`, run as `binary`: `resume` set,
/// it continues that conversation (claude `--resume <id>`, cursor `--resume <chat id>`); unset, it
/// starts it (claude `--session-id <id>`).
pub fn agent_tab_argv(
    spec: &CodingAgentSpec,
    binary: &Path,
    conversation_id: &str,
    resume: bool,
) -> Result<Vec<String>, SpecError> {
    let flags: &[&str] = if resume { &["resume"] } else { &[] };
    spec.render_run_argv(
        binary,
        &[
            ("session_id", conversation_id),
            ("chat_id", conversation_id),
        ],
        flags,
    )
}

/// Whether a tab of `spec` can resume a given conversation: its conversation is the daemon's session
/// id or one the agent minted. A worktree's own (`--continue`) or a resume token read off an exit
/// is not the tab's to name.
///
/// TODO(opencode-cli): a tab resumes its worktree's last conversation, which is main's, not its own.
/// TODO(muse-cli): same as opencode: `--continue` is per worktree.
/// TODO(warp-cli): a tab does not capture the exit-hook token a resume needs.
pub fn tab_conversation_is_resumable(spec: &CodingAgentSpec) -> bool {
    matches!(
        spec.conversation(),
        ConversationSlot::DaemonSessionId { .. } | ConversationSlot::Minted { .. }
    )
}

/// The `agent` launch node of a tab of `harness` in `conversation_id`, marked `resumable: false`
/// when its harness cannot resume a given conversation.
pub fn agent_launch_node(harness: &str, conversation_id: &str, resumable: bool) -> LaunchNode {
    let mut node = LaunchNode::agent(harness, conversation_id);
    if !resumable {
        node.properties
            .insert(RESUMABLE_PROPERTY.to_string(), "false".to_string());
    }
    node
}

/// A new agent tab, ready to start: what it runs, the conversation it holds and whether a resume can
/// name that conversation.
pub struct NewAgentTab {
    pub argv: Vec<String>,
    pub conversation_id: String,
    pub resumable: bool,
}

/// Settle a new agent tab of session type `kind` in `worktree` for the session's `os_user`: its
/// conversation — the spec's own rule, a fresh id for a `daemon_session_id` one, a chat the agent
/// mints for a `minted` one — and the argv that starts it. A tab is never the session's own
/// conversation. On a supervised host, for a user other than this daemon's, the agent is the user's
/// and its chat is minted by them, through the supervisor (`session_user_shell`), as a start does.
pub async fn new_agent_tab(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    coding_agents: &HostCodingAgents,
    kind: &str,
    worktree: &Path,
    os_user: &str,
) -> Result<NewAgentTab, Status> {
    let users_shell = session_user_shell(fs, os_user);
    let as_user = users_shell
        .as_ref()
        .map(|shell| (os_user, shell as &dyn RemoteShell));
    new_agent_tab_as(coding_agents, kind, worktree, as_user).await
}

/// [`new_agent_tab`] with the session user's shell already settled: `Some((os_user, shell))` on a
/// supervised host, `None` when this daemon is the user or no supervisor brokers this host.
pub(crate) async fn new_agent_tab_as(
    coding_agents: &HostCodingAgents,
    kind: &str,
    worktree: &Path,
    as_user: Option<(&str, &dyn RemoteShell)>,
) -> Result<NewAgentTab, Status> {
    let spec = coding_agents
        .agents()
        .for_session_type(kind)
        .ok_or_else(|| Status::invalid_argument(format!("unknown terminal kind {kind:?}")))?;
    // The binary is the agent spec's (`#agent-tools 19/19`): on a supervised host, the one the
    // user's own shell finds; otherwise resolved on this host — its `binary.env`, then the host's
    // search — refusing what is found nowhere.
    let agent = match as_user {
        Some((os_user, shell)) => {
            coding_agents
                .resolve_for_user(&spec.id, None, os_user, shell)
                .await
        }
        None => coding_agents.resolve(&spec.id, None),
    }
    .map_err(|e| Status::failed_precondition(e.to_string()))?;
    let fresh_id = uuid::Uuid::now_v7().to_string();
    let conversation = start_conversation(ConversationStart {
        spec: &agent.spec,
        binary: &agent.tool.binary,
        worktree,
        env_base: &agent.env_base,
        env: &[],
        session_id: &fresh_id,
        target: None,
        as_user: as_user.map(|(_, shell)| shell),
    })
    .await?;
    let conversation_id = conversation.usage_id().map_or(fresh_id, str::to_string);
    let argv = agent_tab_argv(&agent.spec, &agent.tool.binary, &conversation_id, false)
        .map_err(|e| Status::failed_precondition(e.to_string()))?;
    Ok(NewAgentTab {
        argv,
        conversation_id,
        resumable: tab_conversation_is_resumable(&agent.spec),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use std::sync::Arc;
    use tddy_actions_testing::a_tool_host;
    use tddy_remote_shell_testing::{ExecOutput, InMemoryShell};

    /// Cursor's agent, kept in the session's user's home, which this daemon cannot search.
    const THE_USERS_AGENT: &str = "/home/mantas/.local/bin/agent";
    /// The chat the user's agent mints for the tab.
    const THE_TABS_CHAT: &str = "7b2e4c10-3d5f-4a8e-9c61-0f2d8e4a7b93";

    /// The built-in coding agents on a daemon host that has `tddy-tools` but not Cursor's agent: on a
    /// supervised host the agent is installed for the user, not for the daemon.
    fn coding_agents_without_cursor_for_the_daemon(dir: &Path) -> HostCodingAgents {
        let registry = tddy_coding_agent_specs::load_agent_registry(
            &tddy_fs_testing::DiskFs,
            Path::new("/nonexistent/tools"),
        )
        .expect("the built-in coding agents load");
        let tools = dir.join("tddy-tools");
        std::fs::write(&tools, "#!/bin/sh\n").unwrap();
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&tools, std::fs::Permissions::from_mode(0o755)).unwrap();
        let var = registry
            .get("tddy-tools")
            .and_then(|def| def.binary.env.clone())
            .expect("tddy-tools names its binary's variable");
        HostCodingAgents::new(
            registry,
            Arc::new(
                a_tool_host(std::sync::Arc::new(tddy_fs_testing::DiskFs))
                    .with_envs(vec![(var, tools.to_string_lossy().into_owned())])
                    .build(),
            ),
        )
    }

    /// The session's user's shell on a supervised host: it finds their agent and mints the chat.
    fn the_users_shell() -> InMemoryShell {
        let shell = InMemoryShell::new("os-user");
        shell.answers_when(|request| {
            if request.command.starts_with("command -v agent") {
                Some(ExecOutput::succeeded(format!("{THE_USERS_AGENT}\n")))
            } else if request.command.contains("'create-chat'") {
                Some(ExecOutput::succeeded(format!("{THE_TABS_CHAT}\n")))
            } else {
                None
            }
        });
        shell
    }

    #[tokio::test]
    async fn a_supervised_users_agent_tab_runs_their_agent_in_a_chat_they_minted() {
        // Given a supervised host whose daemon has no Cursor agent, and the user's shell
        let dir = tempfile::tempdir().unwrap();
        let agents = coding_agents_without_cursor_for_the_daemon(dir.path());
        let users_shell = the_users_shell();

        // When a new cursor tab is settled for the session's user
        let tab = new_agent_tab_as(
            &agents,
            "cursor-cli",
            dir.path(),
            Some(("mantas", &users_shell as &dyn RemoteShell)),
        )
        .await
        .map(|tab| (tab.argv.first().cloned(), tab.conversation_id));

        // Then the tab runs the user's agent, in the chat the user minted
        assert_eq!(
            tab.map_err(|status| status.message().to_string()),
            Ok((Some(THE_USERS_AGENT.to_string()), THE_TABS_CHAT.to_string()))
        );
    }

    #[tokio::test]
    async fn a_supervised_users_restored_agent_tab_runs_their_agent() {
        // Given a supervised host whose daemon has no Cursor agent, and the user's shell
        let dir = tempfile::tempdir().unwrap();
        let agents = coding_agents_without_cursor_for_the_daemon(dir.path());
        let users_shell = the_users_shell();

        // When a recorded cursor tab's argv is rebuilt to resume its chat
        let argv = super::super::roster::tab_argv_as(
            &agents,
            "cursor-cli",
            THE_TABS_CHAT,
            true,
            Some(("mantas", &users_shell as &dyn RemoteShell)),
        )
        .await
        .map(|argv| argv.first().cloned())
        .map_err(|error| error.to_string());

        // Then the tab runs the user's agent
        assert_eq!(argv, Ok(Some(THE_USERS_AGENT.to_string())));
    }
}
