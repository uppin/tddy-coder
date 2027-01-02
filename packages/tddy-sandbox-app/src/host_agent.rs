//! The agent half of a `sandboxed` session: `claude` running **on this host**, with every native
//! route to the checkout withdrawn and every `mcp__tddy-tools__*` call dispatched into the jail.
//!
//! PRD: `docs/ft/coder/sandboxed-codebase-mode.md`.
//!
//! The mirror image of `spawn.rs`. There, the app builds a jail with an agent inside it and the
//! host answers the agent's tool calls; here the app builds a jail with the *codebase* inside it
//! and the agent, unconfined, asks the jail. The agent is an ordinary child of this process with
//! inherited stdio — it has the real controlling terminal, so there is no PTY, no terminal bridge
//! and no OSC resize convention on this path.
//!
//! What makes the placement hold is three things and nothing else: the MCP server the agent spawns
//! dispatches over the socket this app serves ([`host_mcp_env`]); the agent's native filesystem and
//! shell tools are hard-disabled ([`build_host_agent_argv`]); and the checkout's own configuration
//! — its `.mcp.json` and its `.claude/settings.json` hooks, neither of which is a *tool* — is never
//! loaded, because the agent's working directory is a repository nobody audited.
//!
//! The session's specialized agents ride along on the first of those three. A roster is read by
//! `tddy_tools::session_agents::subagents_from_env` in whichever process runs `tddy-tools --mcp`, and in
//! this mode that process is the host one this module configures — so seeding it is the same env
//! overlay every other mode writes ([`crate::spawn::subagent_env_overlay`]), carried in the MCP
//! server's `env` block instead of the jail's.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use tddy_actions_tools::{render_argv, TemplateParams};
use tddy_coding_agent_specs::claude_tools::{
    build_claude_allowlist, build_claude_disallowlist, PERMISSION_PROMPT_TOOL,
};
use tddy_coding_agent_specs::slots::{self, McpServerCommand, SlotInputs};
use tddy_coding_agent_specs::{McpSlot, HOST_AGENT_VARIANT};

use crate::agent_spec::ChosenAgent;

/// `RUST_LOG` for the host `tddy-tools --mcp` server when the session names no level, matching what
/// the in-jail server defaults to — the two are the same program answering the same tool calls, so
/// a session's logs should not change shape with the placement.
const DEFAULT_MCP_RUST_LOG: &str = "info,tddy_tools=debug,tddy_discovery=debug";

/// What a host-run agent is spawned with.
pub struct HostAgentArgs {
    /// The agent that runs on this host — its spec's `host_agent` variant is the argv's shape.
    pub agent: ChosenAgent,
    pub model: String,
    pub permission_mode: String,
    pub session_id: String,
    /// Where the agent's MCP config is written.
    ///
    /// **This must be a directory no jail grant covers**, and in a `sandboxed` session that means
    /// the session's `host/` dir rather than anything under `sandbox/`. The file written here
    /// names the `command` and `env` an *unconfined* host process is launched with on every MCP
    /// (re)connect, so a jail that could rewrite it would not need to escape — this host would run
    /// its payload for it. The jail's own scratch tree is writable by the confined build by
    /// design; that is what makes it the one place this may never be.
    pub host_config_dir: PathBuf,
    pub tddy_tools_path: PathBuf,
    /// The socket this app serves, over which the agent's `tddy-tools --mcp` reaches the jail.
    pub tool_ipc_socket: PathBuf,
    /// Extra args forwarded verbatim to `claude`.
    pub claude_args: Vec<String>,
    /// `RUST_LOG` for the host `tddy-tools --mcp` server.
    pub mcp_log_level: Option<String>,
    /// Where the MCP server's own logs are persisted, when the session has an egress dir.
    pub egress_dir: Option<PathBuf>,
    /// Exec tools the session's subagent defs replace.
    pub replaced_tools: Vec<String>,
    /// The session's resolved specialized-agent defs (`crate::config::resolve_session_agents`).
    ///
    /// Seeded into the host `tddy-tools --mcp` server's env, which is where a roster has always
    /// been read from — the other modes' server happens to run inside the jail, this one's does
    /// not, and neither the reader nor the format cares. Empty means no agent is wired, and the
    /// conversation tools are then not advertised at all.
    pub specialized_defs: Vec<tddy_discovery::agent_def::SpecializedAgentDef>,
}

/// The `env` block for the host `tddy-tools --mcp` server.
///
/// `TDDY_SANDBOX_TOOL_IPC` is the whole mechanism: `tddy-tools` already selects
/// `SessionToolTransport::SandboxIpc` from it and speaks `ExecuteTool` over the socket. Who is on
/// the other end was never its concern — in every other mode that is the in-jail runner relaying
/// *outwards*, and here it is this app relaying *inwards*.
///
/// The same variable is what makes a wired-in specialized agent reach the codebase: it is what
/// `subagent_codebase_access_from_env` detects, so the agent's own read/glob/grep loop is dispatched
/// into the jail exactly like the main agent's tool calls, rather than reading this host directly.
/// Its *model* traffic is not — see the PRD's § Specialized subagents.
pub(crate) fn host_mcp_env(
    tool_ipc_socket: &Path,
    mcp_log_level: Option<&str>,
    egress_dir: Option<&Path>,
    specialized_defs: &[tddy_discovery::agent_def::SpecializedAgentDef],
) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    env.insert(
        "TDDY_SANDBOX_TOOL_IPC".to_string(),
        tool_ipc_socket.to_string_lossy().into_owned(),
    );
    // The roster, in the same `TDDY_SUBAGENT`/`TDDY_SUBAGENTS_JSON` shape the jail's env carries in
    // every other mode. One overlay builder for both placements, so a def resolved here means what
    // it means there.
    env.extend(crate::spawn::subagent_env_overlay(specialized_defs));
    // Same two files the in-jail server writes (`spawn::agent_exec_plan_for_jail`), under the same
    // session egress dir: a dispatch that never reached the jail leaves a record
    // here instead of vanishing into the stderr the agent captured from its MCP child.
    if let Some(egress_dir) = egress_dir {
        env.insert(
            "TDDY_TOOLS_LOG_FILE".to_string(),
            egress_dir
                .join("tddy-tools.mcp.log")
                .to_string_lossy()
                .into_owned(),
        );
        env.insert(
            "TDDY_TOOLS_ACCOUNTING_FILE".to_string(),
            egress_dir
                .join("accounting.json")
                .to_string_lossy()
                .into_owned(),
        );
    }
    env.insert(
        "RUST_LOG".to_string(),
        mcp_log_level.unwrap_or(DEFAULT_MCP_RUST_LOG).to_string(),
    );
    env
}

/// Build the argv for the host-run agent, MCP block included.
///
/// Rendered from the agent's spec like every other launch: the run template, then the spec's
/// `host_agent` variant (the flags that keep the *checkout's own* configuration from executing on
/// this host — `--strict-mcp-config` loads only the servers named by the registration below, and
/// `--setting-sources user` drops the checkout's hooks — and every native filesystem and shell tool
/// withdrawn, which on this host would reach the checkout directly), the pass-through args, and the
/// slots.
pub fn build_host_agent_argv(args: HostAgentArgs) -> Result<Vec<String>> {
    let HostAgentArgs {
        agent,
        model,
        permission_mode,
        session_id,
        host_config_dir,
        tddy_tools_path,
        tool_ipc_socket,
        claude_args,
        mcp_log_level,
        egress_dir,
        replaced_tools,
        specialized_defs,
    } = args;

    let mut spec = agent.spec.clone();
    let mut slot_args = tddy_coding_agent_specs::variant_args(&spec, HOST_AGENT_VARIANT)?;
    let natives = spec
        .agent
        .variants
        .get(HOST_AGENT_VARIANT)
        .map(|variant| variant.withdraw_native.clone())
        .unwrap_or_default();
    // The variant passes the strict flag; the slot must not pass it a second time.
    if let McpSlot::File { strict_flag, .. } = &mut spec.agent.mcp {
        *strict_flag = None;
    }

    // Pass-through args go after the fixed flags but BEFORE the MCP block, which ends in the
    // variadic `--mcp-config`: a bare positional (a trailing prompt) placed after it would be
    // greedily swallowed as another config path. The in-jail spawn lives under the same rule.
    slot_args.extend(claude_args);

    let mcp_env = host_mcp_env(
        &tool_ipc_socket,
        mcp_log_level.as_deref(),
        egress_dir.as_deref(),
        &specialized_defs,
    );
    let replaced: Vec<&str> = replaced_tools.iter().map(String::as_str).collect();
    // A tool a subagent replaced is withdrawn in both its forms, minus what the variant already
    // names, so no tool is named twice.
    let denied_tools: Vec<String> = build_claude_disallowlist(&replaced)
        .into_iter()
        .filter(|tool| !natives.contains(tool))
        .collect();
    let rendered = slots::render(
        &tddy_fs::DiskFs,
        &spec,
        &SlotInputs {
            workdir: host_config_dir.clone(),
            scratch_dir: host_config_dir.clone(),
            mcp_server: Some(McpServerCommand {
                name: crate::agent_spec::TOOL_SERVER_DEP.to_string(),
                command: tddy_tools_path,
                args: vec!["--mcp".to_string()],
                env: mcp_env,
                cwd: None,
            }),
            // The conversation tools are advertised exactly when there is someone to converse with
            // — the same condition the roster's own server applies, expressed here because the argv
            // is fixed before that server exists. A def's `replaces:` applies either way: a tool
            // the session took away stays taken away wherever the agent happens to run.
            allowed_tools: build_claude_allowlist(!specialized_defs.is_empty(), &replaced),
            denied_tools,
            permission_prompt_tool: Some(PERMISSION_PROMPT_TOOL.to_string()),
            preamble: None,
            append_system_prompt_file: None,
            hooks: None,
            home: None,
            session_id: None,
        },
    )?;
    for (path, contents) in &rendered.files {
        if let Some(dir) = path.parent() {
            crate::app_fs()
                .create_dir_all(dir)
                .with_context(|| format!("create MCP config dir {}", dir.display()))?;
        }
        crate::app_fs()
            .write_atomic(path, contents, None)
            .with_context(|| format!("write MCP config: {}", path.display()))?;
    }
    slot_args.extend(rendered.argv_extra);

    let permission_mode = Some(permission_mode.trim())
        .filter(|mode| !mode.is_empty())
        .unwrap_or("auto");
    let mut params = TemplateParams::new()
        .with("session_id", &session_id)
        .with("permission_mode", permission_mode)
        .with_list("slots", slot_args);
    if !model.trim().is_empty() {
        params = params.with("model", model.trim());
    }
    Ok(render_argv(&spec.run, &agent.tool, &params)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    // ─── The host-run agent ─────────────────────────────────────────────────────
    //
    // Feature: docs/ft/coder/sandboxed-codebase-mode.md (criteria 7, 8)
    // Changeset: docs/dev/changesets/2026-09-05-sandboxed-codebase-mode-the-jail-holds-the-code.md

    const TOOL_SOCKET: &str = "/tmp/tddy-sandboxed-codebase.sock";

    /// Claude as its embedded spec declares it, resolved to a binary that exists nowhere: the argv is
    /// rendered, never run.
    fn a_claude_agent() -> ChosenAgent {
        ChosenAgent {
            id: "claude".to_string(),
            spec: tddy_coding_agent_specs::embedded_spec("claude").expect("claude's embedded spec"),
            defs: Vec::new(),
            tool: tddy_actions_tools::ResolvedTool {
                id: "claude".to_string(),
                command: "claude".to_string(),
                binary: PathBuf::from("/usr/local/bin/claude"),
                reads: Vec::new(),
                network: Default::default(),
            },
            deps: Vec::new(),
        }
    }

    fn a_host_agent(host_config_dir: &Path) -> HostAgentArgs {
        HostAgentArgs {
            agent: a_claude_agent(),
            model: "opus".to_string(),
            permission_mode: "auto".to_string(),
            session_id: "sandboxed-codebase-session".to_string(),
            host_config_dir: host_config_dir.to_path_buf(),
            tddy_tools_path: PathBuf::from("/opt/tddy/tddy-tools"),
            tool_ipc_socket: PathBuf::from(TOOL_SOCKET),
            claude_args: vec![],
            mcp_log_level: None,
            egress_dir: None,
            replaced_tools: vec![],
            specialized_defs: vec![],
        }
    }

    /// A def as `config::resolve_session_agents` hands one over: an endpoint this host reaches by
    /// itself, which is the whole of what a specialized agent needs from wherever it is run.
    fn a_specialized_agent_named(name: &str) -> tddy_discovery::agent_def::SpecializedAgentDef {
        tddy_discovery::agent_def::SpecializedAgentDef {
            name: name.to_string(),
            label: None,
            model: "qwen2.5-coder:7b".to_string(),
            base_url: "http://localhost:11434".to_string(),
            api_key: None,
            system_prompt: None,
            system_prompt_path: None,
            tools: vec![tddy_discovery::agent_def::SubagentTool::Read],
            max_turns: 10,
            replaces: vec![],
            usage_notes: None,
        }
    }

    fn value_after<'a>(argv: &'a [String], flag: &str) -> Option<&'a str> {
        argv.iter()
            .position(|arg| arg == flag)
            .and_then(|at| argv.get(at + 1))
            .map(String::as_str)
    }

    fn values_after(argv: &[String], flag: &str) -> HashSet<String> {
        argv.windows(2)
            .filter(|w| w[0] == flag)
            .map(|w| w[1].clone())
            .collect()
    }

    /// The one line that makes the whole placement work: the agent's MCP server is told to dispatch
    /// over this app's socket, so every tool call lands in the jail instead of on this host.
    #[test]
    fn the_host_agents_mcp_server_dispatches_through_the_apps_tool_socket() {
        // Given / When
        let env = host_mcp_env(Path::new(TOOL_SOCKET), None, None, &[]);

        // Then
        assert_eq!(
            env.get("TDDY_SANDBOX_TOOL_IPC").map(String::as_str),
            Some(TOOL_SOCKET),
            "env was: {env:?}"
        );
    }

    /// The MCP server's own logs are persisted where the session's other egress lands, so a broken
    /// dispatch leaves evidence instead of vanishing into the agent's captured stderr.
    #[test]
    fn the_host_agents_mcp_server_persists_its_logs_under_the_session_egress_dir() {
        // Given
        let egress = PathBuf::from("/tmp/session/egress");

        // When
        let env = host_mcp_env(Path::new(TOOL_SOCKET), None, Some(&egress), &[]);

        // Then
        let log_file = env
            .get("TDDY_TOOLS_LOG_FILE")
            .expect("the MCP server's log file must be set when the session has an egress dir");
        assert!(
            log_file.starts_with("/tmp/session/egress"),
            "the log must land under the session egress dir; got: {log_file}"
        );
    }

    /// The roster is read from the env of whichever process runs `tddy-tools --mcp`, and in this
    /// mode that process runs here. Seeding it is the same overlay the other modes write into the
    /// jail — a different placement, not a different mechanism.
    #[test]
    fn the_host_agents_mcp_server_carries_the_roster_the_session_wired() {
        // Given
        let defs = vec![a_specialized_agent_named("explorer")];

        // When
        let env = host_mcp_env(Path::new(TOOL_SOCKET), None, None, &defs);

        // Then
        assert_eq!(
            env.get("TDDY_SUBAGENT").map(String::as_str),
            Some("explorer"),
            "env was: {env:?}"
        );
        assert!(
            env.get("TDDY_SUBAGENTS_JSON")
                .is_some_and(|json| json.contains("explorer")),
            "the server must be seeded with the def itself, not only its name; env was: {env:?}"
        );
    }

    /// And a session that wired none seeds none: an empty roster is the absence of the variable,
    /// not an empty value, so the server has nothing to fail to parse.
    #[test]
    fn the_host_agents_mcp_server_carries_no_roster_when_the_session_wired_none() {
        // Given / When
        let env = host_mcp_env(Path::new(TOOL_SOCKET), None, None, &[]);

        // Then
        assert!(
            !env.contains_key("TDDY_SUBAGENTS_JSON") && !env.contains_key("TDDY_SUBAGENT"),
            "env was: {env:?}"
        );
    }

    /// The argv is fixed before the MCP server exists, so the conversation tools have to be allowed
    /// at launch for an agent the session wired at launch.
    #[test]
    fn the_host_agent_may_call_the_conversation_tools_of_an_agent_the_session_wired() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");
        let mut args = a_host_agent(host_config.path());
        args.specialized_defs = vec![a_specialized_agent_named("explorer")];

        // When
        let argv = build_host_agent_argv(args).expect("argv must build");

        // Then
        let allowed = values_after(&argv, "--allowedTools");
        for tool in [
            "subagent_new_session",
            "subagent_prompt",
            "subagent_await",
            "subagent_cancel",
        ] {
            let prefixed = format!("mcp__tddy-tools__{tool}");
            assert!(
                allowed.contains(&prefixed),
                "the host agent must be allowed to call {prefixed}; allow-list was: {allowed:?}"
            );
        }
    }

    /// With no agent wired there is nobody to converse with, and a tool the session's MCP server
    /// never advertises must not be pre-approved either.
    #[test]
    fn the_host_agent_is_offered_no_conversation_tools_when_the_session_wired_no_agent() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");

        // When
        let argv =
            build_host_agent_argv(a_host_agent(host_config.path())).expect("argv must build");

        // Then
        let allowed = values_after(&argv, "--allowedTools");
        assert!(
            !allowed
                .iter()
                .any(|tool| tool.starts_with("mcp__tddy-tools__subagent_")),
            "allow-list was: {allowed:?}"
        );
    }

    /// The agent keeps the full jailed tool surface.
    #[test]
    fn the_host_agent_keeps_every_mcp_exec_tool() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");

        // When
        let argv =
            build_host_agent_argv(a_host_agent(host_config.path())).expect("argv must build");

        // Then
        let allowed = values_after(&argv, "--allowedTools");
        for tool in tddy_coding_agent_specs::claude_tools::workspace_exec_tool_names() {
            let prefixed = format!("mcp__tddy-tools__{tool}");
            assert!(
                allowed.contains(&prefixed),
                "the host agent must keep {prefixed}; allow-list was: {allowed:?}"
            );
        }
    }

    /// …and loses every native one. Unconfined on the host, a single surviving `Bash` or `Write`
    /// would make the jail decorative.
    #[test]
    fn the_host_agent_loses_every_native_filesystem_and_shell_tool() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");

        // When
        let argv =
            build_host_agent_argv(a_host_agent(host_config.path())).expect("argv must build");

        // Then
        let disallowed = values_after(&argv, "--disallowedTools");
        for native in ["Read", "Write", "Edit", "Grep", "Glob", "Bash"] {
            assert!(
                disallowed.contains(native),
                "native {native} must be withdrawn; disallow-list was: {disallowed:?}"
            );
        }
    }

    /// A `.mcp.json` in the checkout would launch MCP servers as **unconfined host processes** the
    /// moment the agent starts in that directory. They are not tools, so no `--disallowedTools`
    /// entry touches them — and the premise of this mode is that the checkout is unaudited.
    #[test]
    fn the_host_agent_ignores_any_mcp_servers_the_untrusted_checkout_declares() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");

        // When
        let argv =
            build_host_agent_argv(a_host_agent(host_config.path())).expect("argv must build");

        // Then
        assert!(
            argv.iter().any(|arg| arg == "--strict-mcp-config"),
            "the agent must use only the MCP config this app wrote; argv was: {argv:?}"
        );
    }

    /// The checkout's `.claude/settings.json` can declare **hooks** — shell commands the CLI runs
    /// itself, on this host, without going through a tool. Loading settings from the user's own
    /// home and nowhere else is what keeps the repository's from being read at all.
    #[test]
    fn the_host_agent_loads_settings_only_from_the_users_own_home() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");

        // When
        let argv =
            build_host_agent_argv(a_host_agent(host_config.path())).expect("argv must build");

        // Then
        assert_eq!(
            value_after(&argv, "--setting-sources"),
            Some("user"),
            "neither `project` nor `local` may be loaded from an unaudited checkout; argv was: \
             {argv:?}"
        );
    }

    /// The MCP config the agent is pointed at registers `tddy-tools --mcp` carrying the socket, so
    /// the server the agent spawns is the one wired to the jail.
    #[test]
    fn the_host_agents_mcp_config_registers_tddy_tools_with_the_socket_in_its_env() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");

        // When
        let argv =
            build_host_agent_argv(a_host_agent(host_config.path())).expect("argv must build");

        // Then
        let config_path = values_after(&argv, "--mcp-config")
            .into_iter()
            .next()
            .expect("the argv must register an MCP config");
        let config: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&config_path).expect("read MCP config"))
                .expect("the MCP config must be JSON");
        let server = &config["mcpServers"]["tddy-tools"];
        assert_eq!(
            server["env"]["TDDY_SANDBOX_TOOL_IPC"].as_str(),
            Some(TOOL_SOCKET),
            "config was: {config}"
        );
        assert_eq!(
            server["args"][0].as_str(),
            Some("--mcp"),
            "config was: {config}"
        );
    }

    /// Pass-through args land before the MCP block. `--mcp-config` is variadic, so a trailing
    /// positional prompt placed after it would be swallowed as another config path — the same
    /// ordering constraint the in-jail spawn already lives under.
    #[test]
    fn pass_through_agent_args_land_before_the_mcp_block() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");
        let mut args = a_host_agent(host_config.path());
        args.claude_args = vec!["implement the feature".to_string()];

        // When
        let argv = build_host_agent_argv(args).expect("argv must build");

        // Then
        let prompt_at = argv
            .iter()
            .position(|arg| arg == "implement the feature")
            .expect("the pass-through prompt must be in the argv");
        let mcp_config_at = argv
            .iter()
            .position(|arg| arg == "--mcp-config")
            .expect("the argv must register an MCP config");
        assert!(
            prompt_at < mcp_config_at,
            "a trailing positional after --mcp-config is swallowed as a config path; argv was: {argv:?}"
        );
    }

    /// A subagent's replacements still apply: running on the host does not hand back a tool the
    /// session took away. Both spellings are withdrawn, because both are things this agent could
    /// otherwise type — the native tool and the jailed one that is this mode's only route.
    #[test]
    fn the_host_agent_still_loses_a_tool_one_of_its_subagents_replaced() {
        // Given
        let host_config = tempfile::tempdir().expect("host config tempdir");
        let mut args = a_host_agent(host_config.path());
        args.specialized_defs = vec![a_specialized_agent_named("explorer")];
        args.replaced_tools = vec!["Grep".to_string()];

        // When
        let argv = build_host_agent_argv(args).expect("argv must build");

        // Then
        let disallowed = values_after(&argv, "--disallowedTools");
        assert!(
            disallowed.contains("mcp__tddy-tools__Grep") && disallowed.contains("Grep"),
            "argv was: {argv:?}"
        );
    }
}
