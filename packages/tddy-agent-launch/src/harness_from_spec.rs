//! What a CLI agent launch binds when it renders its tool definition
//! (`tddy-coding-agent-specs/specs/*.yaml`) — on the host through
//! [`crate::spec_launch::launch_host_pty`], in a jail through
//! [`crate::launch_ports::LaunchSessions::launch_jailed`] — and the spec-driven refusal of a
//! placement the spec excludes.
//!
//! Feature docs: `docs/ft/daemon/{claude,cursor,opencode,muse,warp}-cli-session.md`.
//!
//! Nothing here builds an argv: these are the template parameters the specs name. A resume is
//! `resume` for the agents that continue their worktree's session (`--continue`), `resume_token`
//! for Warp, whose token the `warp-resume-token` adapter read off the last run, and the
//! conversation id (`session_id`, `chat_id`) for an agent whose `coding_agent.conversation` names
//! one.

use std::sync::Arc;

use tddy_actions_tools::TemplateParams;
use tddy_coding_agent_specs::api::session_type::LaunchKind;
use tddy_coding_agent_specs::{
    is_no_agent_session_type, routed_agent, Capability, CodingAgentRegistry, CodingAgentSpec,
    Placement,
};
use tddy_core::adapters::{LaunchAdapters, ResumeTokenAdapter};
use tddy_core::provider_route::RoutedAgent;
use tddy_rpc::Status;
use tddy_worktree_service_api::api::branch_intent::BranchIntentPolicy;

use crate::cursor_from_spec::NodeLauncher;
use crate::launch_ports::LaunchSessions;
use crate::spec_launch::{HostAgent, HostCodingAgents};

/// The `opencode` tool's id in the agent registry.
pub const OPENCODE_AGENT_ID: &str = "opencode";
/// The `muse` tool's id in the agent registry.
pub const MUSE_AGENT_ID: &str = "muse";
/// The `warp` tool's id in the agent registry.
pub const WARP_AGENT_ID: &str = "warp";

/// One start or resume of a CLI harness, as its spec's template is rendered for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HarnessLaunch<'a> {
    /// The model the operator chose; empty when none was.
    pub model: &'a str,
    /// The first turn, when the session starts with one.
    pub prompt: Option<&'a str>,
    /// A resume of an existing session rather than its first start.
    pub resume: bool,
    /// The token the agent's last run printed (`harness_resume_token`), when one was recorded.
    pub resume_token: Option<&'a str>,
    /// The daemon's session id, for an agent whose `coding_agent.conversation` is
    /// `daemon_session_id` (`#agent-tools 14/19`): bound as `session_id` (`--session-id`, and
    /// `--resume` with it on a resume).
    pub session_id: Option<&'a str>,
    /// The minted conversation id, for an agent whose conversation is `minted`: bound as `chat_id`.
    pub chat_id: Option<&'a str>,
    /// The hook-reported conversation id, for an agent whose conversation is `hook_reported`: bound as `conversation_id`.
    pub conversation_id: Option<&'a str>,
    /// The permission mode the start chose (`StartSessionRequest.permission_mode`); `None` or blank
    /// leaves the spec's own default (`auto` in claude.yaml).
    pub permission_mode: Option<&'a str>,
    /// `StartSessionRequest.dangerously_skip_permissions`: bound as the
    /// `dangerously_skip_permissions` flag when set.
    pub dangerously_skip_permissions: bool,
    /// The bundled runtime behind a launcher script (`cursor_from_spec::node_launcher_of`): bound as
    /// `node_launcher` and `node_entry`, which a spec's argv runs instead of `{binary}`.
    pub node_launcher: Option<&'a NodeLauncher>,
}

/// The parameters every CLI agent spec's `run.argv` is rendered with: `model` and `prompt` each
/// bound when non-empty (trimmed) on a start; `resume` set on a resume, with `resume_token` bound
/// when a non-blank one was recorded. A resume binds no prompt, and the model only for a
/// conversation by id (`session_id`, `chat_id`) — the agent continues the session it had. The
/// conversation id, the permission mode, `dangerously_skip_permissions` and a node launcher are
/// bound on both, each when given.
pub fn harness_template_params(launch: &HarnessLaunch<'_>) -> TemplateParams {
    let by_id = launch.session_id.is_some() || launch.chat_id.is_some();
    let mut params = TemplateParams::new();
    if let Some(launcher) = launch.node_launcher {
        params = params
            .with("node_launcher", &launcher.node.to_string_lossy())
            .with("node_entry", &launcher.entry.to_string_lossy());
    }
    let params = params
        .with_opt("session_id", non_blank(launch.session_id))
        .with_opt("chat_id", non_blank(launch.chat_id))
        .with_opt("conversation_id", non_blank(launch.conversation_id))
        .with_opt("permission_mode", non_blank(launch.permission_mode))
        .with_flag(
            "dangerously_skip_permissions",
            launch.dangerously_skip_permissions,
        );
    if launch.resume {
        // A resume by an id re-binds the recorded model (the bespoke resume passed `--model`); a
        // resume by the worktree or a token binds neither model nor prompt.
        let model = if by_id {
            non_blank(Some(launch.model))
        } else {
            None
        };
        return params
            .with_flag("resume", true)
            .with_opt("resume_token", non_blank(launch.resume_token))
            .with_opt("model", model);
    }
    params
        .with_opt("model", non_blank(Some(launch.model)))
        .with_opt("prompt", non_blank(launch.prompt))
}

/// `value` trimmed, or `None` when nothing but whitespace is left.
fn non_blank(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// `Ok` when `spec`'s placements include `placement`; otherwise `FAILED_PRECONDITION` naming the
/// session type and the placements the spec declares — the refusal of a sandboxed `warp-cli`
/// start, read from `warp.yaml`'s `placements: [host]` instead of `sandboxed_agent_kind`'s match.
pub fn require_spec_placement(
    spec: &CodingAgentSpec,
    session_type: &str,
    placement: Placement,
) -> Result<(), Status> {
    spec.require_placement(placement).map_err(|error| {
        Status::failed_precondition(format!(
            "the sandbox runner does not host {session_type}: {error}"
        ))
    })
}

/// A CLI session type the specs launch, as the launch path reads it: its name as a static string, the
/// spec that launches it and what its provider route is built from. It replaces the
/// `CliHarness` descriptor on the spec-driven paths; every field has a home in the spec or the route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CliSessionType {
    /// The session type's name (`opencode-cli`), interned: the worktree and branch policy take a
    /// static string, and an agent dropped into `<tddyhome>/tools` has no static name of its own.
    pub name: &'static str,
    /// The id of the spec that launches the session type (`opencode`), interned.
    pub spec_id: &'static str,
    /// What the session's provider route is built from: its spec's id, product and route support
    /// (`routed_agent`). An agent whose spec declares no route is refused when a route is asked of
    /// it, naming its product.
    pub route: RoutedAgent,
}

/// `name` as a `'static` string, one allocation per distinct name for the life of the process: the
/// names are agent ids and session types, a handful per host.
fn interned(name: &str) -> &'static str {
    static NAMES: std::sync::Mutex<std::collections::BTreeSet<&'static str>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(existing) = names.get(name) {
        return existing;
    }
    let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
    names.insert(leaked);
    leaked
}

/// How a session of a requested session type is launched on this host: the one dispatch a start
/// and a resume make, read from the declarations — never from the session type's spelling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SessionLaunch {
    /// [`tddy_coding_agent_specs::NO_AGENT_SESSION_TYPE`]: a session with no agent of its own.
    NoAgent,
    /// A coding agent's CLI session, launched from its spec.
    AgentCli(CliSessionType),
    /// A `tddy-coder` tool session.
    TddyCoder,
}

/// How a session of `session_type` is launched, from the session types `agents` declare. Refused
/// (`INVALID_ARGUMENT`) when it is empty, and when it is neither the no-agent session type nor a
/// declared one — naming the value refused and the session types this host offers. A request error,
/// so a start checks it before it creates anything.
pub(crate) fn requested_session_launch(
    agents: &HostCodingAgents,
    session_type: &str,
) -> Result<SessionLaunch, Status> {
    let session_type = session_type.trim();
    if session_type.is_empty() {
        return Err(Status::invalid_argument(format!(
            "session_type is required; this host offers {}",
            agents.agents().offered_session_types()
        )));
    }
    declared_session_launch(agents, session_type)?.ok_or_else(|| {
        Status::invalid_argument(
            agents
                .agents()
                .undeclared_session_type_message(session_type),
        )
    })
}

/// How a session of `session_type` is launched, `None` when nothing declares it.
fn declared_session_launch(
    agents: &HostCodingAgents,
    session_type: &str,
) -> Result<Option<SessionLaunch>, Status> {
    if is_no_agent_session_type(session_type) {
        return Ok(Some(SessionLaunch::NoAgent));
    }
    let Some(declared) = agents.agents().session_type(session_type) else {
        return Ok(None);
    };
    match declared.launch {
        LaunchKind::AgentCli => {
            cli_session_type(agents, session_type).map(|kind| Some(SessionLaunch::AgentCli(kind)))
        }
        LaunchKind::TddyCoder => Ok(Some(SessionLaunch::TddyCoder)),
    }
}

/// How a recorded session resumes, from the session type its record names as this host declares
/// it: as [`requested_session_launch`], except that a record is not a request, so a session type
/// this host no longer declares is `FAILED_PRECONDITION`, naming it.
///
/// A record that names no session type is a legacy one: `tddy-coder` wrote its sessions without
/// one until it began recording the session type its host declares for the `tddy_coder` launch.
/// Such a record resumes by respawning the tool its `tool` field names; one that names neither
/// cannot be resumed.
///
/// TODO(session-types): the `tool`-field rule serves only legacy records already on disk — every
/// record written now names its session type. Drop it once no such record needs to resume.
pub(crate) fn recorded_session_launch(
    agents: &HostCodingAgents,
    recorded_session_type: Option<&str>,
    recorded_tool: Option<&str>,
) -> Result<SessionLaunch, Status> {
    let recorded = recorded_session_type.unwrap_or("").trim();
    if recorded.is_empty() {
        return match recorded_tool.map(str::trim).filter(|tool| !tool.is_empty()) {
            Some(_) => Ok(SessionLaunch::TddyCoder),
            None => Err(Status::failed_precondition(
                "the session records neither a session type nor a tool, so this host cannot tell \
                 how to resume it",
            )),
        };
    }
    declared_session_launch(agents, recorded)?.ok_or_else(|| {
        Status::failed_precondition(format!(
            "the session records {}",
            agents.agents().undeclared_session_type_message(recorded)
        ))
    })
}

/// The CLI session type `session_type` names, from the coding agents this host has: `None` for a
/// declared session type that is no agent's CLI launch (a tool or no-agent session), and a refusal
/// for one nothing on this host declares — no spec launches it — or on a host with no coding agents
/// at all. Every CLI agent starts, resumes and re-attaches through the one generic launch from what
/// this returns; nothing reads which agent it is (`#agent-tools 17/19`).
pub(crate) fn cli_launcher(
    agents: Option<&HostCodingAgents>,
    session_type: &str,
) -> Result<Option<CliSessionType>, Status> {
    let agents = agents.ok_or_else(|| no_coding_agents_for(session_type))?;
    match declared_session_launch(agents, session_type)? {
        Some(SessionLaunch::AgentCli(kind)) => Ok(Some(kind)),
        Some(SessionLaunch::NoAgent | SessionLaunch::TddyCoder) => Ok(None),
        None => Err(Status::failed_precondition(format!(
            "no coding agent spec launches {session_type}"
        ))),
    }
}

/// The refusal of a `session_type` start, resume or re-attach on a host with no coding agents: the
/// spec is the only launch a CLI agent has, so there is no hand-built one to fall back to.
fn no_coding_agents_for(session_type: &str) -> Status {
    Status::failed_precondition(format!(
        "this host has no coding agents installed: a {session_type} session is launched from its \
         tool definition"
    ))
}

/// The CLI session type a recorded session re-attaches as after a daemon restart, read from the
/// coding agents this daemon installed — never from `<tddyhome>/tools`, and never defaulted: a
/// record without a session type, or with one that is no CLI agent's, is `None` (nothing to
/// re-attach), and a host with no coding agents is refused like a start.
pub(crate) fn recorded_cli_session_type(
    agents: Option<&HostCodingAgents>,
    recorded_session_type: Option<&str>,
) -> Result<Option<CliSessionType>, Status> {
    match recorded_session_type {
        Some(session_type) => cli_launcher(agents, session_type),
        None => Ok(None),
    }
}

/// The CLI session type a conversation or pr-stack child of a session runs: its parent session's
/// own (`parent_session_type`, as the parent's `.session.yaml` records it) — the request a child is
/// spawned from names no agent, and no agent is a default. Refused (`FAILED_PRECONDITION`) when the
/// host has no coding agents, when the parent records no session type, or when the parent's is no
/// CLI agent's.
pub(crate) fn child_session_type(
    agents: Option<&HostCodingAgents>,
    parent_session_type: Option<&str>,
) -> Result<CliSessionType, Status> {
    let parent = parent_session_type.filter(|session_type| !session_type.trim().is_empty());
    let Some(parent) = parent else {
        return Err(Status::failed_precondition(
            "the parent session records no session type: a child runs its parent's agent",
        ));
    };
    cli_launcher(agents, parent)?.ok_or_else(|| {
        Status::failed_precondition(format!(
            "the parent session is a {parent} session, which is no CLI agent's: a child runs its \
             parent's agent"
        ))
    })
}

/// How a session of `kind` resolves its branch fields: the generated branch carries the session
/// type, and a `new_branch_from_base` that names no branch is refused exactly when the agent's spec
/// declares `branch_name_required`. The one branch-intent source of every CLI agent start
/// (`#agent-tools 17/19`), replacing `BranchIntentPolicy::{claude_cli, cursor_cli}`.
pub(crate) fn cli_branch_intent(
    kind: CliSessionType,
    spec: &CodingAgentSpec,
) -> BranchIntentPolicy {
    BranchIntentPolicy::cli_agent(kind.name, spec.has(Capability::BranchNameRequired))
}

/// The CLI session type `session_type` names, refused when no installed spec launches it: there is
/// no other launch for a session type, so a missing spec is an error, not a fall back to a
/// hand-built one.
pub(crate) fn cli_session_type(
    agents: &HostCodingAgents,
    session_type: &str,
) -> Result<CliSessionType, Status> {
    let spec = cli_session_spec(agents.agents(), session_type)?;
    Ok(CliSessionType {
        name: interned(session_type),
        spec_id: interned(&spec.id),
        route: routed_agent(spec),
    })
}

/// The coding agent spec a CLI session type launches from.
fn cli_session_spec<'a>(
    registry: &'a CodingAgentRegistry,
    session_type: &str,
) -> Result<&'a CodingAgentSpec, Status> {
    registry.for_session_type(session_type).ok_or_else(|| {
        Status::failed_precondition(format!("no coding agent spec launches {session_type}"))
    })
}

/// A CLI session's coding agent as this host satisfies it: the session type, the agent resolved from
/// the installed coding agents, and those agents (a jail reads their registry and host). For a
/// session on a target the agent is the target's own
/// ([`crate::target_start_agent::resolve_session_agent_for_target`]): its tool's `binary` is the
/// spec's bare command, never a path of this host; its deps are still this host's.
pub(crate) struct CliSessionAgent {
    pub kind: CliSessionType,
    pub agent: HostAgent,
    pub agents: Arc<HostCodingAgents>,
}

/// The coding agent a CLI session of `kind` launches as `os_user`: on a supervised host where
/// `os_user` differs from the daemon user, the agent's own binary is resolved inside `os_user`'s
/// environment ([`HostCodingAgents::resolve_for_user`], `#supervised-rpi5` 5/5) — a daemon-installed
/// `claude` is never launched for a user who does not hold it; anywhere else exactly
/// [`resolve_session_agent`], byte-for-byte.
pub(crate) async fn resolve_session_agent_for_user(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    agents: &Arc<HostCodingAgents>,
    kind: CliSessionType,
    os_user: &str,
) -> Result<CliSessionAgent, Status> {
    if let Some(shell) = tddy_session_split::service_util::supervised_shell_for_user(fs, os_user) {
        let agents = Arc::clone(agents);
        let agent = agents
            .resolve_for_user(kind.spec_id, None, os_user, shell.as_ref())
            .await
            .map_err(|e| Status::failed_precondition(e.to_string()))?;
        return Ok(CliSessionAgent {
            kind,
            agent,
            agents,
        });
    }
    resolve_session_agent(agents, kind)
}

/// The coding agent a CLI session of `kind` launches, resolved before anything is cut or spawned.
/// The spec is the only launch these sessions have, so there is no hand-built one to use.
pub(crate) fn resolve_session_agent(
    agents: &Arc<HostCodingAgents>,
    kind: CliSessionType,
) -> Result<CliSessionAgent, Status> {
    let agents = Arc::clone(agents);
    let agent = agents
        .resolve(kind.spec_id, None)
        .map_err(|e| Status::failed_precondition(e.to_string()))?;
    Ok(CliSessionAgent {
        kind,
        agent,
        agents,
    })
}

/// The resume-token adapter `spec` reads a resume token with; `None` for an agent resumed by its
/// worktree (`--continue`), which has no token to read.
pub(crate) fn resume_token_adapter(
    spec: &CodingAgentSpec,
) -> Result<Option<Arc<dyn ResumeTokenAdapter>>, Status> {
    let Some(slot) = &spec.agent.resume else {
        return Ok(None);
    };
    LaunchAdapters::builtin()
        .resume_token(&slot.adapter)
        .map(Some)
        .ok_or_else(|| {
            Status::internal(format!(
                "{} names the resume adapter {}, which this build does not have",
                spec.id, slot.adapter
            ))
        })
}

/// The resume-token adapter the spec of a recorded `session_type` session reads a resume token
/// with, read from the coding agents this daemon installed — the launch's own source — by a tmux
/// re-attach after a daemon restart. `None` for an agent resumed by its worktree.
pub(crate) fn recorded_resume_token_adapter(
    agents: Option<&HostCodingAgents>,
    session_type: &str,
) -> Result<Option<Arc<dyn ResumeTokenAdapter>>, Status> {
    let agents = agents.ok_or_else(|| no_coding_agents_for(session_type))?;
    resume_token_adapter(cli_session_spec(agents.agents(), session_type)?)
}

impl LaunchSessions {
    /// Refuses a sandboxed start of `session_type` when the spec of its agent places that agent off
    /// the jail. The spec is read from the coding agents this host has installed, the source of
    /// every launch.
    pub(crate) fn require_sandbox_placement(&self, session_type: &str) -> Result<(), Status> {
        require_spec_placement(
            cli_session_spec(self.coding_agents.agents(), session_type)?,
            session_type,
            Placement::Jail,
        )
    }
}

#[cfg(test)]
mod cli_agent_dispatch_unit_tests;

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use std::path::PathBuf;
    use tddy_actions_tools::RunSection;
    use tddy_coding_agent_specs::{CodingAgentSection, WARP_SPEC_YAML};
    use tddy_rpc::Code;

    use super::*;

    #[test]
    fn a_cursor_start_binds_the_chat_model_and_prompt_it_was_given() {
        // When
        let params = harness_template_params(&HarnessLaunch {
            model: "composer-2.5",
            prompt: Some("  fix it  "),
            chat_id: Some("chat-1"),
            ..HarnessLaunch::default()
        });

        // Then
        assert_eq!(
            params,
            TemplateParams::new()
                .with("chat_id", "chat-1")
                .with("model", "composer-2.5")
                .with("prompt", "fix it")
        );
    }

    #[test]
    fn a_node_launcher_binds_its_node_and_entry() {
        // Given
        let launcher = NodeLauncher {
            node: PathBuf::from("/opt/cursor-agent/versions/2026.10.1/node"),
            entry: PathBuf::from("/opt/cursor-agent/versions/2026.10.1/index.js"),
        };

        // When
        let params = harness_template_params(&HarnessLaunch {
            chat_id: Some("chat-1"),
            node_launcher: Some(&launcher),
            ..HarnessLaunch::default()
        });

        // Then
        assert_eq!(
            params,
            TemplateParams::new()
                .with("chat_id", "chat-1")
                .with("node_launcher", "/opt/cursor-agent/versions/2026.10.1/node")
                .with(
                    "node_entry",
                    "/opt/cursor-agent/versions/2026.10.1/index.js"
                )
        );
    }

    #[test]
    fn a_start_binds_the_model_and_prompt_it_was_given() {
        // When
        let params = harness_template_params(&HarnessLaunch {
            model: "anthropic/claude-sonnet-4-5",
            prompt: Some("  fix the build  "),
            ..HarnessLaunch::default()
        });

        // Then
        assert_eq!(
            params,
            TemplateParams::new()
                .with("model", "anthropic/claude-sonnet-4-5")
                .with("prompt", "fix the build")
        );
    }

    #[test]
    fn a_start_with_an_empty_model_and_a_blank_prompt_binds_nothing() {
        // When
        let params = harness_template_params(&HarnessLaunch {
            model: "",
            prompt: Some("   "),
            ..HarnessLaunch::default()
        });

        // Then
        assert_eq!(params, TemplateParams::new());
    }

    #[test]
    fn a_resume_sets_resume_and_binds_neither_model_nor_prompt() {
        // When
        let params = harness_template_params(&HarnessLaunch {
            model: "muse-spark-1.3",
            prompt: Some("go on"),
            resume: true,
            ..HarnessLaunch::default()
        });

        // Then
        assert_eq!(params, TemplateParams::new().with_flag("resume", true));
    }

    #[test]
    fn a_resume_with_a_recorded_token_binds_it_and_a_blank_one_is_left_unbound() {
        // When
        let recorded = harness_template_params(&HarnessLaunch {
            resume: true,
            resume_token: Some(" 01JB7Q2N5W "),
            ..HarnessLaunch::default()
        });
        let blank = harness_template_params(&HarnessLaunch {
            resume: true,
            resume_token: Some("  "),
            ..HarnessLaunch::default()
        });

        // Then
        assert_eq!(
            (recorded, blank),
            (
                TemplateParams::new()
                    .with_flag("resume", true)
                    .with("resume_token", "01JB7Q2N5W"),
                TemplateParams::new().with_flag("resume", true),
            )
        );
    }

    #[test]
    fn a_start_binds_the_session_id_chat_id_permission_mode_and_skip_flag_it_was_given() {
        // When
        let params = harness_template_params(&HarnessLaunch {
            model: "opus",
            session_id: Some("0190-claude"),
            chat_id: Some("chat-0042"),
            permission_mode: Some(" plan "),
            dangerously_skip_permissions: true,
            ..HarnessLaunch::default()
        });

        // Then
        assert_eq!(
            params,
            TemplateParams::new()
                .with("model", "opus")
                .with("session_id", "0190-claude")
                .with("chat_id", "chat-0042")
                .with("permission_mode", "plan")
                .with_flag("dangerously_skip_permissions", true)
        );
    }

    #[test]
    fn a_resume_by_an_id_binds_the_recorded_model_and_the_id_and_a_worktree_resume_binds_neither() {
        // When
        let by_session_id = harness_template_params(&HarnessLaunch {
            model: "opus",
            resume: true,
            session_id: Some("0190-claude"),
            ..HarnessLaunch::default()
        });
        let by_chat = harness_template_params(&HarnessLaunch {
            model: "composer-2.5",
            resume: true,
            chat_id: Some("chat-0042"),
            ..HarnessLaunch::default()
        });
        let by_worktree = harness_template_params(&HarnessLaunch {
            model: "anthropic/claude-sonnet-4-5",
            resume: true,
            ..HarnessLaunch::default()
        });

        // Then
        assert_eq!(
            (by_session_id, by_chat, by_worktree),
            (
                TemplateParams::new()
                    .with_flag("resume", true)
                    .with("model", "opus")
                    .with("session_id", "0190-claude"),
                TemplateParams::new()
                    .with_flag("resume", true)
                    .with("model", "composer-2.5")
                    .with("chat_id", "chat-0042"),
                TemplateParams::new().with_flag("resume", true),
            )
        );
    }

    /// The built-in `id` resolved to `/usr/local/bin/<command>`.
    fn a_host_agent(id: &str) -> HostAgent {
        let spec = tddy_coding_agent_specs::embedded_spec(id).expect("the spec is built in");
        HostAgent {
            tool: tddy_actions_tools::ResolvedTool {
                id: id.to_string(),
                command: id.to_string(),
                binary: PathBuf::from(format!("/usr/local/bin/{id}")),
                reads: Vec::new(),
                network: Default::default(),
            },
            spec,
            deps: Vec::new(),
            env_base: tddy_coding_agent_specs::AgentEnvBase::builtin(),
        }
    }

    /// `agent`'s rendered argv for `launch`, with no slots.
    fn argv_of(agent: &HostAgent, launch: &HarnessLaunch<'_>) -> Vec<String> {
        crate::spec_launch::plan_host_pty_on(
            &tddy_fs_testing::DiskFs,
            agent,
            &harness_template_params(launch),
            &tddy_coding_agent_specs::slots::RenderedSlots::default(),
        )
        .expect("the spec renders")
        .argv
    }

    #[test]
    fn the_claude_spec_renders_through_the_generic_parameters_the_argv_the_bespoke_launch_built() {
        // Given
        let claude = a_host_agent("claude");

        // When — a start with no permission mode chosen, and its resume
        let start = argv_of(
            &claude,
            &HarnessLaunch {
                model: "opus",
                prompt: Some("fix the build"),
                session_id: Some("0190-claude"),
                ..HarnessLaunch::default()
            },
        );
        let resume = argv_of(
            &claude,
            &HarnessLaunch {
                model: "opus",
                resume: true,
                session_id: Some("0190-claude"),
                ..HarnessLaunch::default()
            },
        );

        // Then — byte-identical to `claude_template_params`' render: the default permission mode
        // is `auto`
        assert_eq!(
            (start, resume),
            (
                [
                    "/usr/local/bin/claude",
                    "--model",
                    "opus",
                    "--session-id",
                    "0190-claude",
                    "--permission-mode",
                    "auto",
                    "fix the build",
                ]
                .map(str::to_string)
                .to_vec(),
                [
                    "/usr/local/bin/claude",
                    "--model",
                    "opus",
                    "--resume",
                    "0190-claude",
                    "--permission-mode",
                    "auto",
                ]
                .map(str::to_string)
                .to_vec(),
            )
        );
    }

    #[test]
    fn the_cursor_spec_renders_through_the_generic_parameters_the_argv_the_bespoke_launch_built() {
        // When
        let argv = argv_of(
            &a_host_agent("cursor"),
            &HarnessLaunch {
                model: "composer-2.5",
                prompt: Some("fix the build"),
                chat_id: Some("chat-0042"),
                ..HarnessLaunch::default()
            },
        );

        // Then
        assert_eq!(
            argv,
            [
                "/usr/local/bin/cursor",
                "--resume",
                "chat-0042",
                "--model",
                "composer-2.5",
                "fix the build",
            ]
            .map(str::to_string)
            .to_vec()
        );
    }

    #[test]
    fn opencode_muse_and_warp_render_the_same_argv_whatever_conversation_parameters_are_bound() {
        // Given — a start and a resume, each with and without the claude/cursor parameters
        let plain_start = HarnessLaunch {
            model: "a-model",
            prompt: Some("go"),
            ..HarnessLaunch::default()
        };
        let plain_resume = HarnessLaunch {
            resume: true,
            resume_token: Some("tok-123"),
            ..HarnessLaunch::default()
        };
        let with_ids = |launch: HarnessLaunch<'static>| HarnessLaunch {
            session_id: Some("0190-agent"),
            chat_id: Some("chat-0042"),
            permission_mode: Some("plan"),
            dangerously_skip_permissions: true,
            ..launch
        };

        // When
        let renders: Vec<(bool, bool)> = ["opencode", "muse", "warp"]
            .into_iter()
            .map(|id| {
                let agent = a_host_agent(id);
                (
                    argv_of(&agent, &plain_start) == argv_of(&agent, &with_ids(plain_start)),
                    argv_of(&agent, &plain_resume) == argv_of(&agent, &with_ids(plain_resume)),
                )
            })
            .collect();

        // Then
        assert_eq!(renders, vec![(true, true); 3]);
    }

    /// `warp.yaml`, read straight from its YAML.
    fn the_builtin_warp_spec() -> CodingAgentSpec {
        let document: serde_yaml::Value = serde_yaml::from_str(WARP_SPEC_YAML).unwrap();
        let run: RunSection = serde_yaml::from_value(document["run"].clone()).unwrap();
        let agent: CodingAgentSection =
            serde_yaml::from_value(document["extensions"]["coding_agent"].clone()).unwrap();
        CodingAgentSpec {
            id: WARP_AGENT_ID.to_string(),
            run,
            agent,
        }
    }

    #[test]
    fn a_jailed_warp_is_refused_failed_precondition_naming_its_placements() {
        // When
        let refused = require_spec_placement(&the_builtin_warp_spec(), "warp-cli", Placement::Jail)
            .map_err(|status| (status.code, status.message));

        // Then
        assert_eq!(
            refused,
            Err((
                Code::FailedPrecondition,
                "the sandbox runner does not host warp-cli: warp cannot run in the jail: its \
                 spec's placements are [host]"
                    .to_string()
            ))
        );
    }

    #[test]
    fn a_host_warp_is_admitted() {
        // When
        let admitted =
            require_spec_placement(&the_builtin_warp_spec(), "warp-cli", Placement::Host)
                .map_err(|status| status.message);

        // Then
        assert_eq!(admitted, Ok(()));
    }

    #[tokio::test]
    async fn for_user_matches_host_resolution_without_a_supervisor() {
        // Given the built-in agents and one stub binary every `*_BINARY` env names (the host
        // running this test installs no `claude`), and no supervised backend installed
        use std::os::unix::fs::PermissionsExt as _;
        use tddy_actions_contract::ToolHost;
        struct EveryBinaryAt(PathBuf);
        impl ToolHost for EveryBinaryAt {
            fn env_var(&self, name: &str) -> Option<String> {
                name.ends_with("_BINARY")
                    .then(|| self.0.display().to_string())
            }
            fn path_dirs(&self) -> Vec<PathBuf> {
                Vec::new()
            }
            fn is_executable_file(&self, path: &std::path::Path) -> bool {
                tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs())
                    .build()
                    .is_executable_file(path)
            }
            fn canonicalize(&self, path: &std::path::Path) -> std::io::Result<PathBuf> {
                tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs())
                    .build()
                    .canonicalize(path)
            }
        }
        let bin_dir = tempfile::tempdir().expect("a bin directory");
        let stub = bin_dir.path().join("stub-binary");
        std::fs::write(&stub, "#!/bin/sh\n").expect("a stub binary");
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755))
            .expect("an executable stub binary");
        let empty_tools_dir = tempfile::tempdir().expect("an empty tools dir");
        let agents = Arc::new(HostCodingAgents::new(
            tddy_coding_agent_specs::load_agent_registry(
                &tddy_fs_testing::DiskFs,
                empty_tools_dir.path(),
            )
            .expect("the built-in coding agents load"),
            Arc::new(EveryBinaryAt(stub)),
        ));
        let kind = cli_session_type(&agents, "claude-cli").expect("a built-in CLI session type");

        // When resolving for a user on an unsupervised host
        let for_user = resolve_session_agent_for_user(
            &tddy_fs_testing::disk_fs(),
            &agents,
            kind.clone(),
            "someuser",
        )
        .await
        .expect("the agent resolves");
        let on_host = resolve_session_agent(&agents, kind).expect("the agent resolves");

        // Then the per-user path is the host path, binary for binary
        assert_eq!(for_user.kind, on_host.kind);
        assert_eq!(for_user.agent, on_host.agent);
    }
}
