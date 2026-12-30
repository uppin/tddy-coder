//! What a daemon-launched claude-cli or cursor-cli agent is given so it can notify its operator
//! with `tddy-tools notify` (`#home-inbox` 1/8).
//!
//! Two parts:
//!
//! - **The environment** ([`notify_env_pairs`]): the session it runs in, the OS user that owns it,
//!   its hook token and how to reach the daemon. These are the credentials its hooks already carry
//!   in its per-session hooks file, so exporting them grants the agent nothing it could not
//!   already do.
//! - **The guidance** ([`AGENT_NOTIFY_GUIDANCE`]): one paragraph appended to a claude-cli agent's
//!   system prompt, telling it the command exists and when — and when not — to use it.
//!
//! A session with a standing role (the project-home main) has no shell to run the command in, so it
//! is given neither ([`agent_notify_unless_role`], [`resumed_agent_notify_launch`]).

use std::path::{Path, PathBuf};

use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_kernel_config::daemon_hook_urls;
use tddy_rpc::Status;
use tddy_service_interface::session_activity::notify_env;

/// The paragraph a claude-cli agent's system prompt is given about `tddy-tools notify`.
pub const AGENT_NOTIFY_GUIDANCE: &str = include_str!("agent_notify_guidance.md");

/// The file in the session directory that holds the system prompt a claude-cli agent appends.
const NOTIFY_SYSTEM_PROMPT_FILE: &str = "agent-system-prompt.md";

/// The `(name, value)` pairs `tddy-tools notify` reads its session from
/// ([`tddy_service_interface::session_activity::notify_env`]).
///
/// The daemon is named by exactly one of two variables: `TDDY_DAEMON_SOCKET` when `daemon_socket`
/// is given — an embedded daemon serves no HTTP RPC, so a URL there would reach nothing — and
/// `TDDY_DAEMON_URL` otherwise.
#[must_use]
pub fn notify_env_pairs(
    session_id: &str,
    os_user: &str,
    hook_token: &str,
    daemon_url: &str,
    daemon_socket: Option<&Path>,
) -> Vec<(String, String)> {
    let daemon = match daemon_socket {
        Some(socket) => (
            notify_env::DAEMON_SOCKET,
            socket.to_string_lossy().into_owned(),
        ),
        None => (notify_env::DAEMON_URL, daemon_url.to_string()),
    };
    [
        (notify_env::SESSION_ID, session_id.to_string()),
        (notify_env::OS_USER, os_user.to_string()),
        (notify_env::HOOK_TOKEN, hook_token.to_string()),
        daemon,
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value))
    .collect()
}

/// What a claude-cli agent is given so it can notify its operator (`#home-inbox` 1/8).
pub struct AgentNotifyLaunch<'a> {
    pub config: &'a DaemonConfig,
    /// The session's OS user's agent-tool socket, which the agent notifies over as its hooks report.
    pub agent_tool_socket: &'a Path,
    pub os_user: &'a str,
    pub session_id: &'a str,
    /// The token the claude-cli hooks installer minted for this session.
    pub hook_token: &'a str,
    /// Where the composed system-prompt file is written.
    pub session_dir: &'a Path,
    /// A managed recipe's orchestration prompt, when the session has one: the guidance is
    /// composed with it, because `claude` takes one `--append-system-prompt-file`.
    pub managed_prompt_file: Option<&'a Path>,
    /// How the agent reports to the orchestrator that started it (`#orchestra` 2/9), when one did:
    /// appended to the system prompt after the notify guidance.
    pub back_channel_guidance: Option<&'a str>,
}

/// The notify environment and the system-prompt file a claude-cli agent is launched with.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct AgentNotifyWiring {
    /// [`notify_env_pairs`] for this session.
    pub env: Vec<(String, String)>,
    /// The file `claude` appends to its system prompt: the notify guidance, followed by the
    /// managed recipe's prompt when there is one.
    pub append_system_prompt_file: Option<PathBuf>,
}

/// [`agent_notify_launch`] through the filesystem port.
pub fn agent_notify_launch_on(
    fs: &dyn tddy_fs_contract::Fs,
    launch: AgentNotifyLaunch<'_>,
) -> Result<AgentNotifyWiring, Status> {
    let AgentNotifyLaunch {
        config,
        agent_tool_socket,
        os_user,
        session_id,
        hook_token,
        session_dir,
        managed_prompt_file,
        back_channel_guidance,
    } = launch;
    let daemon_url = daemon_hook_urls::advertise_daemon_url(config);
    let env = notify_env_pairs(
        session_id,
        os_user,
        hook_token,
        &daemon_url,
        Some(agent_tool_socket),
    );
    let prompt_file = session_dir.join(NOTIFY_SYSTEM_PROMPT_FILE);
    fs.write(
        &prompt_file,
        composed_system_prompt_on(fs, managed_prompt_file, back_channel_guidance)?.as_bytes(),
    )
    .map_err(|e| {
        Status::internal(format!(
            "failed to write the system prompt {}: {e}",
            prompt_file.display()
        ))
    })?;
    Ok(AgentNotifyWiring {
        env,
        append_system_prompt_file: Some(prompt_file),
    })
}

/// The notify guidance, then the back-channel guidance when there is one, followed by the managed
/// recipe's prompt read from `managed_prompt_file`.
fn composed_system_prompt_on(
    fs: &dyn tddy_fs_contract::Fs,
    managed_prompt_file: Option<&Path>,
    back_channel_guidance: Option<&str>,
) -> Result<String, Status> {
    let guidance = match back_channel_guidance {
        Some(back_channel) => format!(
            "{}\n\n{}",
            AGENT_NOTIFY_GUIDANCE.trim_end(),
            back_channel.trim_end()
        ),
        None => AGENT_NOTIFY_GUIDANCE.trim_end().to_string(),
    };
    let Some(file) = managed_prompt_file else {
        return Ok(guidance);
    };
    let recipe_prompt = fs.read_to_string(file).map_err(|e| {
        Status::internal(format!(
            "failed to read the recipe prompt {}: {e}",
            file.display()
        ))
    })?;
    Ok(format!("{guidance}\n\n{recipe_prompt}"))
}

/// A start's system-prompt file, with the notify wiring applied unless the session has a standing
/// role: `env_extra` gains the notify environment and the composed file is returned. A session
/// with a role (`role_name` non-empty) keeps `launch.managed_prompt_file` and gains nothing.
pub fn agent_notify_unless_role(
    fs: &dyn tddy_fs_contract::Fs,
    role_name: &str,
    launch: AgentNotifyLaunch<'_>,
    env_extra: &mut Vec<(String, String)>,
) -> Result<Option<PathBuf>, Status> {
    if !role_name.is_empty() {
        return Ok(launch.managed_prompt_file.map(Path::to_path_buf));
    }
    let notify = agent_notify_launch_on(fs, launch)?;
    env_extra.extend(notify.env);
    Ok(notify.append_system_prompt_file)
}

/// The own-session credentials an agent without `operator_notify` is given so its shell's
/// `tddy-tools` (`git-ssh`) can call its session's daemon: the notify environment alone, with no
/// system prompt — the agent is never told about `notify`. Empty for a session with a standing
/// role, which has no shell to run the command in.
#[must_use]
pub fn own_session_env(
    config: &DaemonConfig,
    agent_tool_socket: &Path,
    os_user: &str,
    session_id: &str,
    hook_token: &str,
    role_name: &str,
) -> Vec<(String, String)> {
    if !role_name.is_empty() || hook_token.is_empty() {
        return Vec::new();
    }
    notify_env_pairs(
        session_id,
        os_user,
        hook_token,
        &daemon_hook_urls::advertise_daemon_url(config),
        Some(agent_tool_socket),
    )
}

/// The stopped session a claude-cli agent is resumed in: whose it is, where it lives, and what its
/// `.session.yaml` recorded.
pub struct ResumedSession<'a> {
    pub os_user: &'a str,
    pub session_dir: &'a Path,
    pub meta: &'a tddy_core::SessionMetadata,
}

/// What a resumed claude-cli agent is given again: the same wiring as at its start, built from the
/// hook token its `.session.yaml` recorded. A session that recorded none — a sandboxed one has no
/// hooks — and a session with a standing role are given nothing. `back_channel_guidance` is the
/// guidance the session's start gave it (`#orchestra` 2/9), appended again.
pub fn resumed_agent_notify_launch(
    fs: &dyn tddy_fs_contract::Fs,
    config: &DaemonConfig,
    agent_tool_socket: &Path,
    resumed: ResumedSession<'_>,
    managed_prompt_file: Option<&Path>,
    back_channel_guidance: Option<&str>,
) -> Result<AgentNotifyWiring, Status> {
    let ResumedSession {
        os_user,
        session_dir,
        meta,
    } = resumed;
    if !meta.session_role.as_deref().unwrap_or("").is_empty() {
        return Ok(AgentNotifyWiring::default());
    }
    let Some(hook_token) = meta.hook_token.as_deref().filter(|token| !token.is_empty()) else {
        return Ok(AgentNotifyWiring::default());
    };
    agent_notify_launch_on(
        fs,
        AgentNotifyLaunch {
            config,
            agent_tool_socket,
            os_user,
            session_id: &meta.session_id,
            hook_token,
            session_dir,
            managed_prompt_file,
            back_channel_guidance,
        },
    )
}
