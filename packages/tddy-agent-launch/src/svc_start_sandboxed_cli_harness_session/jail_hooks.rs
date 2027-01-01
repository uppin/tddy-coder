//! The hooks of a jailed harness, written into its worktree to report over the tool-IPC socket.

use super::*;
use tddy_session_activity_api::api::session_records::AnswerWaitRecord;

/// The session a jail's hooks are written for.
pub(super) struct JailHookSession<'a> {
    pub session_dir: &'a Path,
    pub session_id: &'a str,
    pub os_user: &'a str,
    /// Where the answer wait the hooks are written with is recorded.
    pub answer_waits: &'a dyn AnswerWaitRecord,
}

/// The agent's hooks written into `worktree`, each event reporting over the session's tool-IPC
/// socket, when its spec declares `hooks` and its adapter reports over a socket — a jail has no other
/// way to reach the daemon. Returns the per-session token they report with, to be recorded.
pub(super) fn write_jail_hooks(
    fs: &dyn tddy_fs_contract::Fs,
    agent: &HostAgent,
    config: &DaemonConfig,
    worktree: &Path,
    session: &JailHookSession<'_>,
) -> Result<Option<String>, Status> {
    let &JailHookSession {
        session_dir,
        session_id,
        os_user,
        answer_waits,
    } = session;
    let spec = &agent.spec;
    let tddy_tools = agent.dep(TDDY_TOOLS_ID).ok_or_else(|| {
        Status::failed_precondition(format!(
            "the {} tool does not depend on {TDDY_TOOLS_ID}",
            spec.id
        ))
    })?;
    let tddy_tools_path = tddy_tools.binary.to_string_lossy().into_owned();
    if !spec.has(tddy_coding_agent_specs::Capability::Hooks)
        || !hooks_report_over_the_agent_tool_socket(spec)
    {
        return Ok(None);
    }
    let adapter = tddy_coding_agent_specs::slots::hooks::adapter(&spec.agent.hooks.adapter)
        .map_err(|e| Status::internal(e.to_string()))?;
    // A jail takes no argv hooks: its launch renders slots with `hooks: None`, and this file is
    // the only hooks a jailed start installs. An argv adapter (Muse's `-c hooks=…`) installs
    // nothing here, and the jailed session runs hookless — as a jailed Claude session does.
    if adapter.delivery() == HooksDelivery::Argv {
        return Ok(None);
    }
    let hook_token = uuid::Uuid::new_v4().to_string();
    let daemon_socket = tool_ipc_socket(fs, session_id)
        .to_string_lossy()
        .into_owned();
    let daemon_url = tddy_daemon_kernel_config::daemon_hook_urls::advertise_daemon_url(config);
    let params = HookCommandParams {
        tddy_tools_path: &tddy_tools_path,
        daemon_url: &daemon_url,
        session_id,
        os_user,
        hook_token: &hook_token,
        daemon_socket: Some(&daemon_socket),
        answer_wait_secs: spec.answer_wait_secs(),
        remote_log: None,
        route_env: &[],
        orchestrator_guard: false,
    };
    crate::claude_cli_spawn_steps::record_answer_wait_secs(
        answer_waits,
        session_dir,
        spec.answer_wait_secs(),
    )?;
    let RenderedHooks::File(path, bytes) = adapter
        .try_render(worktree, &params)
        .map_err(|e| Status::internal(e.to_string()))?
    else {
        return Ok(None);
    };
    if let Some(parent) = path.parent() {
        fs.create_dir_all(parent)
            .map_err(|e| Status::internal(format!("create {}: {e}", parent.display())))?;
    }
    fs.write_atomic(&path, &bytes, None)
        .map_err(|e| Status::internal(format!("write {}: {e}", path.display())))?;
    Ok(Some(hook_token))
}
