//! The pane a harness runs in: its PTY session, its environment, and its tmux start or resume.

use super::*;

pub(super) fn host_pty_session<'a>(
    cli_manager: &'a Arc<CliSessionManager>,
    session_id: &'a str,
    os_user: &'a str,
    kind: &'a str,
    model: &'a str,
    env: Vec<(String, String)>,
) -> HostPtySession<'a> {
    HostPtySession {
        manager: cli_manager,
        session_id,
        session_type: kind,
        model,
        env,
        os_user: Some(os_user),
    }
}

pub(super) fn pane_agent_env(
    agent: &HostAgent,
    env: Vec<(String, String)>,
) -> Vec<(String, String)> {
    without_the_panes_terminal_variables(agent.env_base.agent_env(
        &agent.spec,
        std::env::vars_os(),
        &env,
    ))
}

pub(super) async fn start_or_resume_in_tmux(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    cli_manager: &Arc<CliSessionManager>,
    run: HarnessRun,
    tmux_launch: crate::cli_harness_tmux::HarnessTmuxLaunch<'_>,
) -> Result<crate::claude_cli_tmux::TmuxLaunched, Status> {
    let launched = if run.resume {
        crate::cli_harness_tmux::resume_harness_in_tmux(
            fs,
            cli_manager,
            tmux_launch,
            run.reattach_only,
        )
        .await?
    } else {
        crate::cli_harness_tmux::start_harness_in_tmux(fs, cli_manager, tmux_launch).await?
    };
    Ok(launched)
}
