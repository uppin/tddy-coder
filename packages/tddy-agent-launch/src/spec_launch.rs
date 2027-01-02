//! The spec-driven host PTY launcher: a coding agent declared as a tool
//! (`tddy-coding-agent-specs`) is resolved on the host, its argv rendered from its `run:` template,
//! its slots written, and it is spawned in a PTY — with nothing agent-specific in this path.
//!
//! Spec: `docs/ft/daemon/claude-cli-session.md` § Launch (`#agent-tools 2/12`). The
//! unsandboxed `claude-cli` start and resume are its first callers; the jail (`#agent-tools 5/12`)
//! reuses the rendering, not this launcher.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_actions_contract::ToolHost;
use tddy_actions_tools::{
    render_argv, ResolvedTool, TemplateParams, ToolDef, ToolError, ToolRegistry, Transport,
};
use tddy_cli_sessions::cli_session_manager::pty_handle::PtyHandle;
use tddy_cli_sessions::cli_session_manager::CliSessionManager;
use tddy_cli_sessions_api::api::ExitHook;
use tddy_coding_agent_specs::slots::{McpServerCommand, RenderedSlots, SlotError};
use tddy_coding_agent_specs::{
    coding_agent_spec_of, CodingAgentRegistry, CodingAgentSpec, CodingAgents, SpecError,
};

/// The coding agents this host can launch: the agent registry
/// (`tddy_coding_agent_specs::load_agent_registry`) and the host its tools resolve against.
///
/// Installed on the session host by the daemon runtime; a host without it refuses every CLI agent's
/// start, resume and child with `FAILED_PRECONDITION`, and re-attaches nothing.
pub struct HostCodingAgents {
    registry: ToolRegistry,
    agents: Arc<CodingAgentRegistry>,
    host: Arc<dyn ToolHost>,
}

impl HostCodingAgents {
    /// The agents of `registry` (a [`tddy_coding_agent_specs::load_agent_registry`] result) on `host`.
    ///
    /// # Panics
    /// When a tool of `registry` has a `coding_agent` extension and no `run:` section — a host
    /// start reads its registry through [`Self::try_new`] and refuses instead.
    pub fn new(registry: ToolRegistry, host: Arc<dyn ToolHost>) -> Self {
        Self::try_new(registry, host).expect("a registry holding only usable coding agents")
    }

    /// [`Self::new`], refused when a tool with a `coding_agent` extension is not a usable agent.
    pub fn try_new(
        registry: ToolRegistry,
        host: Arc<dyn ToolHost>,
    ) -> Result<Self, tddy_coding_agent_specs::RegistryError> {
        let agents = Arc::new(CodingAgentRegistry::from_tools(registry.clone())?);
        Ok(Self {
            registry,
            agents,
            host,
        })
    }

    /// The coding agents among the tools: what a gate asks for an agent's capabilities.
    pub fn agents(&self) -> &CodingAgentRegistry {
        &self.agents
    }

    /// [`Self::agents`], shared with a service that gates on it.
    pub fn agents_shared(&self) -> Arc<CodingAgentRegistry> {
        Arc::clone(&self.agents)
    }

    /// The coding agents `tools_dir` declares now, read afresh: a listing shows a tool file
    /// edited since this host was built.
    pub fn listed_from(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        tools_dir: &Path,
    ) -> Result<Arc<dyn CodingAgents>, tddy_coding_agent_specs::RegistryError> {
        Ok(Arc::new(CodingAgentRegistry::load(fs, tools_dir)?))
    }

    /// Each agent's `usage:` binding by spec id, read from this host's registry — what the
    /// daemon's usage stream evaluates a session with. `None` for a spec that declares none.
    pub fn usage_bindings(
        &self,
    ) -> impl Fn(&str) -> Option<tddy_usage_api::api::UsageSection> + Send + Sync + 'static {
        let agents = self.agents_shared();
        move |spec_id: &str| {
            agents
                .get(spec_id)
                .and_then(|spec| spec.agent.usage.clone())
        }
    }

    pub fn registry(&self) -> &ToolRegistry {
        &self.registry
    }

    /// The host the agents' tools resolve against, and whose environment a jailed tool's
    /// `host-env` secrets are read from.
    pub fn host(&self) -> &dyn ToolHost {
        self.host.as_ref()
    }

    /// Agent `id` resolved on this host: its spec, its own tool and the closure of its deps.
    /// `binary_override` — daemon.yaml `claude_cli.binary_path` until `#agent-tools 12/12` — wins
    /// over the spec's binary resolution when set.
    pub fn resolve(
        &self,
        id: &str,
        binary_override: Option<&Path>,
    ) -> Result<HostAgent, SpecLaunchError> {
        let def = self
            .registry
            .get(id)
            .ok_or_else(|| SpecLaunchError::UnknownAgent(id.to_string()))?;
        let spec = coding_agent_spec_of(def).map_err(SpecLaunchError::Spec)?;
        let (tool, deps) = match binary_override {
            None => {
                let mut closure = self
                    .registry
                    .resolve_closure(&[id], self.host.as_ref())
                    .map_err(SpecLaunchError::Tool)?;
                // The closure lists deps first, so the agent's own tool is last.
                let tool = closure
                    .pop()
                    .ok_or_else(|| SpecLaunchError::UnknownAgent(id.to_string()))?;
                (tool, closure)
            }
            Some(binary) => {
                let dep_ids: Vec<&str> = def.deps.iter().map(String::as_str).collect();
                let deps = self
                    .registry
                    .resolve_closure(&dep_ids, self.host.as_ref())
                    .map_err(SpecLaunchError::Tool)?;
                (self.overridden_tool(def, binary)?, deps)
            }
        };
        Ok(HostAgent {
            spec,
            tool,
            deps,
            env_base: self.agents.agent_env_base().clone(),
        })
    }

    /// Agent `id` as a session on a **target** runs it: its spec, its own tool as the spec's bare
    /// command (`command` and `binary` alike — what the target's login `PATH` resolves, never a
    /// path of this host) and the closure of its deps resolved on this host, since the daemon runs
    /// those itself (`tddy-tools`). The agent's own binary is never looked up here.
    pub fn resolve_for_target(&self, id: &str) -> Result<HostAgent, SpecLaunchError> {
        let def = self
            .registry
            .get(id)
            .ok_or_else(|| SpecLaunchError::UnknownAgent(id.to_string()))?;
        let spec = coding_agent_spec_of(def).map_err(SpecLaunchError::Spec)?;
        let dep_ids: Vec<&str> = def.deps.iter().map(String::as_str).collect();
        let deps = self
            .registry
            .resolve_closure(&dep_ids, self.host.as_ref())
            .map_err(SpecLaunchError::Tool)?;
        let command = def.binary.command.clone();
        Ok(HostAgent {
            spec,
            tool: ResolvedTool {
                id: def.id.clone(),
                command: command.clone(),
                binary: PathBuf::from(command),
                reads: def.reads.clone(),
                network: def.network.clone(),
            },
            deps,
            env_base: self.agents.agent_env_base().clone(),
        })
    }

    /// Resolve coding agent `id` for `os_user` on a supervised host where the daemon user differs
    /// from `os_user`: resolves daemon-owned deps (`tddy-tools`) on `self.host`, and resolves the
    /// agent's own binary inside `os_user`'s environment (`command -v` with `<home>/.local/bin` +
    /// `spawn_path_extra` + `PATH`) through `user_shell`.
    pub async fn resolve_for_user(
        &self,
        id: &str,
        binary_override: Option<&Path>,
        os_user: &str,
        user_shell: &dyn tddy_remote_shell::RemoteShell,
    ) -> Result<HostAgent, SpecLaunchError> {
        let def = self
            .registry
            .get(id)
            .ok_or_else(|| SpecLaunchError::UnknownAgent(id.to_string()))?;
        let spec = coding_agent_spec_of(def).map_err(SpecLaunchError::Spec)?;
        let dep_ids: Vec<&str> = def.deps.iter().map(String::as_str).collect();
        let deps = self
            .registry
            .resolve_closure(&dep_ids, self.host.as_ref())
            .map_err(SpecLaunchError::Tool)?;
        // An explicit override names a path of this host, exactly as [`Self::resolve`] reads it.
        if let Some(binary) = binary_override {
            return Ok(HostAgent {
                spec,
                tool: self.overridden_tool(def, binary)?,
                deps,
                env_base: self.agents.agent_env_base().clone(),
            });
        }
        let tool = self
            .resolve_user_binary(def, os_user, user_shell)
            .await
            .map_err(SpecLaunchError::Tool)?;
        Ok(HostAgent {
            spec,
            tool,
            deps,
            env_base: self.agents.agent_env_base().clone(),
        })
    }

    /// `def`'s own binary as `os_user`'s login shell finds it: `command -v` through `user_shell`,
    /// whose environment carries that user's `$HOME/.local/bin`, `spawn_path_extra` and `PATH`.
    /// The first line of output is the binary; anything else (a failing shell, an empty answer)
    /// is [`ToolError::Unresolvable`], naming the command and the user it was searched for.
    async fn resolve_user_binary(
        &self,
        def: &ToolDef,
        os_user: &str,
        user_shell: &dyn tddy_remote_shell::RemoteShell,
    ) -> Result<ResolvedTool, ToolError> {
        let command = def.binary.command.clone();
        let unresolvable = |reason: String| ToolError::Unresolvable {
            tool: def.id.clone(),
            searched: format!("{command} for {os_user} ({reason})"),
        };
        let output = user_shell
            .exec(tddy_remote_shell::ExecRequest::new(format!(
                "command -v {command}"
            )))
            .await
            .map_err(|error| {
                unresolvable(format!("the user's shell could not be asked: {error}"))
            })?;
        if output.status != 0 {
            return Err(unresolvable(format!("command -v exited {}", output.status)));
        }
        let binary = String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if binary.is_empty() {
            return Err(unresolvable("command -v printed no path".to_string()));
        }
        Ok(ResolvedTool {
            id: def.id.clone(),
            command: def.binary.command.clone(),
            binary: PathBuf::from(binary),
            reads: def.reads.clone(),
            network: def.network.clone(),
        })
    }

    /// `def` as the tool at `binary`, which must be an executable file on this host.
    fn overridden_tool(
        &self,
        def: &ToolDef,
        binary: &Path,
    ) -> Result<ResolvedTool, SpecLaunchError> {
        let unresolvable = |reason: String| {
            SpecLaunchError::Tool(ToolError::Unresolvable {
                tool: def.id.clone(),
                searched: format!("{} ({reason})", binary.display()),
            })
        };
        if !self.host.is_executable_file(binary) {
            return Err(unresolvable("not an executable file".to_string()));
        }
        let canonical = self
            .host
            .canonicalize(binary)
            .map_err(|e| unresolvable(format!("cannot be resolved: {e}")))?;
        Ok(ResolvedTool {
            id: def.id.clone(),
            command: def.binary.command.clone(),
            binary: canonical,
            reads: def.reads.clone(),
            network: def.network.clone(),
        })
    }
}

/// One coding agent as this host satisfies it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAgent {
    pub spec: CodingAgentSpec,
    /// The agent's own tool (`{binary}` in its template).
    pub tool: ResolvedTool,
    /// Its deps, resolved (`tddy-tools`), deps first.
    pub deps: Vec<ResolvedTool>,
    /// The base set the agent's environment keeps from the daemon's: its host registry's
    /// (`#agent-tools 28/28`).
    pub env_base: tddy_coding_agent_specs::AgentEnvBase,
}

impl HostAgent {
    /// The resolved dep `id` (`tddy-tools`, the relay its MCP slot and hooks name).
    pub fn dep(&self, id: &str) -> Option<&ResolvedTool> {
        self.deps.iter().find(|tool| tool.id == id)
    }
}

/// Where a host PTY launch is registered and as whom it runs.
pub struct HostPtySession<'a> {
    pub manager: &'a Arc<CliSessionManager>,
    pub session_id: &'a str,
    /// The session type the terminal is registered under (`claude-cli`).
    pub session_type: &'a str,
    pub model: &'a str,
    /// Set on the process on top of the daemon's and the spec's `run.env`.
    pub env: Vec<(String, String)>,
    /// The session owner; `None` runs the agent as the daemon.
    pub os_user: Option<&'a str>,
}

/// Why a spec-driven launch did not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecLaunchError {
    /// The registry has no tool of that id.
    UnknownAgent(String),
    Tool(ToolError),
    Spec(SpecError),
    /// The launcher runs PTY agents only; a spec declaring another transport is refused.
    TransportNotPty {
        spec: String,
        transport: Transport,
    },
    /// A slot could not be rendered.
    Slots(SlotError),
    /// A slot file could not be written.
    SlotFile {
        path: PathBuf,
        message: String,
    },
    /// The PTY spawn failed.
    Spawn(String),
}

impl fmt::Display for SpecLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownAgent(id) => write!(f, "unknown coding agent {id}"),
            Self::Tool(e) => write!(f, "{e}"),
            Self::Spec(e) => write!(f, "{e}"),
            Self::Slots(e) => write!(f, "{e}"),
            Self::TransportNotPty { spec, transport } => write!(
                f,
                "coding agent {spec} declares transport {transport:?}; the host PTY launcher runs pty agents only"
            ),
            Self::SlotFile { path, message } => {
                write!(f, "slot file {}: {message}", path.display())
            }
            Self::Spawn(message) => write!(f, "failed to spawn the agent: {message}"),
        }
    }
}

impl std::error::Error for SpecLaunchError {}

/// What a spec renders for one host launch: the argv and the spec's own `run.env`, the slot files
/// already written. A launcher that does not spawn through [`launch_host_pty`] — a tmux-run agent
/// (`#tmux-agent`) — starts this argv itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPtyPlan {
    pub argv: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// [`plan_host_pty`] through the filesystem port.
pub fn plan_host_pty_on(
    fs: &dyn tddy_fs_contract::Fs,
    agent: &HostAgent,
    params: &TemplateParams,
    slots: &RenderedSlots,
) -> Result<HostPtyPlan, SpecLaunchError> {
    if agent.spec.run.transport != Transport::Pty {
        return Err(SpecLaunchError::TransportNotPty {
            spec: agent.spec.id.clone(),
            transport: agent.spec.run.transport,
        });
    }
    for (path, bytes) in &slots.files {
        write_slot_file(fs, path, bytes)?;
    }
    let params = params.clone().with_list("slots", slots.argv_extra.clone());
    let argv = render_argv(&agent.spec.run, &agent.tool, &params).map_err(SpecLaunchError::Tool)?;
    let env = agent
        .spec
        .run
        .env
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    Ok(HostPtyPlan { argv, env })
}

/// Spawn `agent` in a PTY in `worktree` from its [`plan_host_pty`], and register the process under
/// `session`. `on_exit` runs once the process has exited, with its terminal's output (a resume
/// token recorder, `#agent-tools 8/12`); `None` runs nothing.
pub async fn launch_host_pty(
    fs: &dyn tddy_fs_contract::Fs,
    agent: &HostAgent,
    params: &TemplateParams,
    slots: &RenderedSlots,
    worktree: &Path,
    session: HostPtySession<'_>,
    on_exit: Option<ExitHook>,
) -> Result<Arc<PtyHandle>, SpecLaunchError> {
    spawn_host_pty(fs, agent, params, slots, worktree, session, on_exit).await
}

async fn spawn_host_pty(
    fs: &dyn tddy_fs_contract::Fs,
    agent: &HostAgent,
    params: &TemplateParams,
    slots: &RenderedSlots,
    worktree: &Path,
    session: HostPtySession<'_>,
    on_exit: Option<ExitHook>,
) -> Result<Arc<PtyHandle>, SpecLaunchError> {
    let HostPtyPlan { argv, env } = plan_host_pty_on(fs, agent, params, slots)?;
    let env: Vec<(String, String)> = env.into_iter().chain(session.env).collect();
    // The PTY child starts from exactly the env the daemon computes (`#agent-tools 28/28`).
    let env = agent
        .env_base
        .agent_env(&agent.spec, std::env::vars_os(), &env);
    session
        .manager
        .spawn_rendered_main(
            session.session_id,
            session.session_type,
            worktree.to_path_buf(),
            session.model,
            argv,
            env,
            session.os_user,
            on_exit,
        )
        .await
        .map_err(|e| SpecLaunchError::Spawn(e.to_string()))
}

/// What a tmux pane runs before the agent, as `sh -c SCRIPT sh "<kept names>" <argv…>`: unset every
/// variable the pane holds except the space-separated names in `$1`, then `exec` the argv.
/// The names are read with a pattern that admits only shell names, so `unset` never fails.
const PANE_WITH_ONLY_THE_AGENT_ENV: &str = r#"keep=" $1 "; shift; for name in $(/usr/bin/env | /usr/bin/sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p'); do case "$keep" in *" $name "*) ;; *) unset "$name" ;; esac; done; exec "$@""#;

/// The variables a tmux pane sets itself, naming the terminal the agent runs in. The pane keeps
/// its own whatever the agent's environment says, and the pane file never sets them: a daemon's
/// `TERM` names the terminal the daemon was started from, not the pane.
pub(crate) const PANE_TERMINAL_VARIABLES: [&str; 4] = ["TERM", "COLORTERM", "TMUX", "TMUX_PANE"];

/// `env`, the agent's whole environment, as a tmux pane is given it: without
/// [`PANE_TERMINAL_VARIABLES`], which the pane sets itself.
pub(crate) fn without_the_panes_terminal_variables(
    env: Vec<(String, String)>,
) -> Vec<(String, String)> {
    env.into_iter()
        .filter(|(name, _)| !PANE_TERMINAL_VARIABLES.contains(&name.as_str()))
        .collect()
}

/// `argv` for a tmux pane, run with only the agent's environment (`#agent-tools 28/28`): `env` is
/// that whole environment, computed by the daemon (`AgentEnvBase::agent_env`) and sourced from
/// the pane file. Of what the pane holds — the tmux server's environment plus that file — only the
/// names `env` sets and the pane's own [`PANE_TERMINAL_VARIABLES`] are kept, every other variable
/// is unset, then the argv is `exec`ed. Names only reach the pane's argv, never values.
pub(crate) fn in_a_pane_with_only_the_agent_env(
    argv: Vec<String>,
    env: &[(String, String)],
) -> Vec<String> {
    let kept = env
        .iter()
        .map(|(name, _)| name.as_str())
        .chain(PANE_TERMINAL_VARIABLES)
        .collect::<Vec<_>>()
        .join(" ");
    [
        "/bin/sh".to_string(),
        "-c".to_string(),
        PANE_WITH_ONLY_THE_AGENT_ENV.to_string(),
        "sh".to_string(),
        kept,
    ]
    .into_iter()
    .chain(argv)
    .collect()
}

fn write_slot_file(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
    bytes: &[u8],
) -> Result<(), SpecLaunchError> {
    let slot_file = |message: String| SpecLaunchError::SlotFile {
        path: path.to_path_buf(),
        message,
    };
    if let Some(parent) = path.parent() {
        fs.create_dir_all(parent)
            .map_err(|e| slot_file(e.to_string()))?;
    }
    fs.write_atomic(path, bytes.as_ref(), None)
        .map_err(|e| slot_file(e.to_string()))
}

/// What a launch hands its agent to call: the tool server it registers, the tools it pre-approves
/// and the tools it withdraws. Rendered by the agent's `mcp`, `tool_allow` and `tool_deny` slots.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentToolset {
    /// `None` registers nothing and adds no flag.
    pub mcp: Option<McpRegistration>,
    pub allowed_tools: Vec<String>,
    pub denied_tools: Vec<String>,
}

/// An MCP server and the directory its registration file is written to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpRegistration {
    pub server: McpServerCommand,
    pub dir: PathBuf,
}

#[cfg(test)]
mod pane_with_only_the_agent_env_tests;
