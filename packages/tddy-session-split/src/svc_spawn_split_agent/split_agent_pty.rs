use std::sync::Arc;

use tddy_cli_sessions_api::api::{ExitHook, MainTerminals, RenderedMain, SessionTerminal};

/// The split agent's PTY: where it runs, what it runs and as whom (`#agent-tools 28/28`).
pub(crate) struct SplitAgentPty<'a> {
    pub(crate) session_id: &'a str,
    pub(crate) session_type: &'a str,
    pub(crate) context_dir: std::path::PathBuf,
    /// The session's per-session tools directory, first on the split agent's `PATH`: where the
    /// agent's `tddy-tools` finds its session through the wrapper.
    pub(crate) session_tools_bin_dir: std::path::PathBuf,
    pub(crate) model: &'a str,
    pub(crate) argv: Vec<String>,
    /// The prompt `argv` ends with, when it carries one.
    pub(crate) prompt: Option<String>,
    /// The launch flags that go into `argv`, before the prompt.
    pub(crate) flags: Vec<String>,
    pub(crate) os_user: Option<&'a str>,
    pub(crate) on_exit: Option<ExitHook>,
}

/// Spawn the split agent `spec` names as its session's main terminal, from the allow-listed
/// environment `base` computes for it (`AgentEnvBase::agent_env`: the base set's variables of the
/// daemon and those `spec`'s `pass_env` names). The agent process is given no `TDDY_*` variable.
pub(crate) async fn spawn_split_agent_pty(
    main_terminals: &dyn MainTerminals,
    spec: &tddy_coding_agent_specs::CodingAgentSpec,
    base: &tddy_coding_agent_specs::AgentEnvBase,
    pty: SplitAgentPty<'_>,
) -> anyhow::Result<Arc<dyn SessionTerminal>> {
    let mut env = base.agent_env(
        spec,
        std::env::vars_os(),
        &spec
            .run
            .env
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect::<Vec<_>>(),
    );
    tddy_core::session_pointer::prepend_path_entry(&mut env, &pty.session_tools_bin_dir);
    main_terminals
        .spawn_main(
            pty.session_id,
            RenderedMain {
                session_type: pty.session_type.to_string(),
                worktree_path: pty.context_dir,
                model: pty.model.to_string(),
                argv: pty.argv,
                prompt: pty.prompt,
                flags: pty.flags,
                env,
                os_user: pty.os_user.map(str::to_string),
                on_exit: pty.on_exit,
            },
        )
        .await
}
