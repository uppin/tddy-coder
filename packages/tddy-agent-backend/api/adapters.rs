//! The stream-adapter port family and the headless renderer port.
//!
//! A coding agent's tool file declares how it is launched; how its output is read is a runtime
//! protocol that cannot be YAML. So a spec only names an adapter, and the implementation's
//! registries map that name to the parser that reads the agent's stream. The traits, the
//! protocol values and the registry name lists live here; the parsers and the registries that
//! hold them stay in the implementation, which implements these ports. A caller that renders
//! an agent's declared slots (`tddy-coding-agent-specs`) takes the registries as these ports
//! and never names the implementation.

use std::collections::BTreeMap;
use std::fmt;
use std::io::BufRead;
use std::path::PathBuf;
use std::sync::Arc;

use tddy_session_store_api::api::error::BackendError;
use tddy_workflow::progress::ProgressEvent;
use tddy_workflow::questions::ClarificationQuestion;

use crate::api::acp::{AcpAgentCommand, AcpAgentHooks, AcpTurnEnd, AcpUpdateSink};
use crate::api::backend::{BackendModels, SessionMode};
use crate::api::provider_route::HarnessRoute;

/// The error a [`HeadlessRenderer`] and a [`StreamAdapter`] report, named here for implementors
/// outside this crate.
pub type AdapterError = BackendError;

/// Result of processing an NDJSON stream from an agent CLI.
#[derive(Debug, Clone)]
pub struct StreamResult {
    pub result_text: String,
    pub session_id: String,
    pub questions: Vec<ClarificationQuestion>,
    /// Raw NDJSON lines from stdout, for debugging when parsing fails.
    pub raw_lines: Vec<String>,
    /// Error messages from result events (e.g. "No conversation found with session ID").
    pub stream_errors: Vec<String>,
}

/// Where an adapter reports what it reads as the stream arrives.
pub struct StreamSinks<'a> {
    /// Each tool-activity or task event.
    pub on_progress: &'a mut dyn FnMut(&ProgressEvent),
    /// The agent's human-readable output, as it streams.
    pub on_raw_output: &'a mut dyn FnMut(&str),
    /// Every raw line, for debug logging; `None` logs nothing.
    pub on_debug_line: Option<&'a mut dyn FnMut(&str)>,
    /// Every raw line, for the conversation log; `None` keeps none.
    pub on_conversation_line: Option<&'a mut dyn FnMut(&str)>,
}

/// One agent's output protocol: how a child's stdout becomes the turn's result, and which exits
/// count as success.
pub trait StreamAdapter: Send + Sync + fmt::Debug {
    /// The name a spec's `adapter:` key names it by.
    fn name(&self) -> &str;

    /// Reads `stdout` to its end, reporting into `sinks` as it goes.
    fn read_stream(
        &self,
        stdout: &mut dyn BufRead,
        sinks: StreamSinks<'_>,
    ) -> Result<StreamResult, BackendError>;

    /// Whether a child that exited with `exit_code` after streaming `stream` succeeded.
    fn exit_ok(&self, exit_code: i32, stream: &StreamResult, exit_ok_if_structured: bool) -> bool;

    /// The detail a failed workflow turn's error carries after its exit code.
    fn failure_detail(&self, stream: &StreamResult, stderr: &str) -> String;

    /// A conversation transcript decoding this stream into `updates`; `None` for an adapter no
    /// conversation driver reads.
    fn transcript(&self, updates: Option<AcpUpdateSink>) -> Option<Box<dyn TurnTranscript>>;
}

/// How a conversation turn's CLI process ended.
#[derive(Debug)]
pub enum TurnEnding<'a> {
    /// The caller cancelled the turn and its process group was killed.
    Cancelled,
    /// The process exited on its own; `stderr` is the tail it kept.
    Exited {
        status: std::process::ExitStatus,
        stderr: &'a str,
    },
}

/// A conversation turn's end: the session the CLI named during it, if any, and its result.
#[derive(Debug)]
pub struct TurnFinished {
    pub session_id: Option<String>,
    pub result: Result<AcpTurnEnd, BackendError>,
}

/// One conversation turn's transcript, fed the CLI's stdout a line at a time.
pub trait TurnTranscript: Send {
    /// One stdout line as it arrives.
    fn push_line(&mut self, line: &str);

    /// The turn's end, once the process has.
    fn finish(self: Box<Self>, ending: TurnEnding<'_>) -> TurnFinished;
}

/// The stream adapters this build registers, by name: the list a spec's `adapter:` key is
/// validated against. The implementation's registry holds exactly these names.
pub const STREAM_ADAPTER_NAMES: &[&str] = &[
    "claude-stream-json",
    "codex-jsonl",
    "cursor-stream",
    "oz-ndjson",
];

/// The launch (model-listing) adapters this build registers, by name.
pub const MODELS_ADAPTER_NAMES: &[&str] =
    &["antigravity-models", "cursor-models", "opencode-models"];

/// The resume-token adapters this build registers, by name.
pub const RESUME_TOKEN_ADAPTER_NAMES: &[&str] = &["warp-resume-token"];

/// The conversation-id adapters this build registers, by name.
pub const CONVERSATION_ID_ADAPTER_NAMES: &[&str] = &["cursor-create-chat"];

/// The ACP hooks adapters this build registers, by name.
pub const ACP_HOOKS_ADAPTER_NAMES: &[&str] = &["codex-acp-login"];

/// The stream adapters of a build, looked up by the name a spec declares. The implementation's
/// `AdapterRegistry` implements this port; a spec renderer takes it as a port (#flat-t4 18).
pub trait StreamAdapterRegistry: Send + Sync + fmt::Debug {
    /// The adapter registered as `name`.
    fn get(&self, name: &str) -> Option<Arc<dyn StreamAdapter>>;
    /// Whether an adapter is registered as `name`.
    fn contains(&self, name: &str) -> bool;
    /// The registered names, in order.
    fn names(&self) -> Vec<String>;
}

/// How an agent's model-listing command's stdout becomes its model catalogue.
pub trait ModelsAdapter: Send + Sync + fmt::Debug {
    /// The name a spec's `coding_agent.models.adapter` names it by.
    fn name(&self) -> &str;

    /// The catalogue `stdout` lists, its default first.
    fn parse_models(&self, stdout: &str) -> BackendModels;
}

/// How a PTY session's terminal output, once its agent exited, yields the token its next launch
/// resumes with.
pub trait ResumeTokenAdapter: Send + Sync + fmt::Debug {
    /// The name a spec's `coding_agent.resume.adapter` names it by.
    fn name(&self) -> &str;

    /// The token `output` last printed; `None` when the run printed none.
    fn resume_token(&self, output: &[u8]) -> Option<String>;
}

/// One mint: the agent's resolved binary, the directory it runs in, the whole environment it
/// is started from, and how long it may take.
#[derive(Debug, Clone, Copy)]
pub struct ConversationMint<'a> {
    pub binary: &'a std::path::Path,
    pub workdir: &'a std::path::Path,
    pub env: &'a [(String, String)],
    pub deadline: std::time::Duration,
}

/// Why a mint produced no conversation id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationMintError {
    /// The mint ran past its deadline and was killed.
    TimedOut { after: std::time::Duration },
    /// The mint could not be run, exited non-zero, or printed something that is not an id.
    Failed(String),
}

impl fmt::Display for ConversationMintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimedOut { after } => {
                write!(
                    f,
                    "no conversation id within {after:?}; the mint was killed"
                )
            }
            Self::Failed(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ConversationMintError {}

/// What the target's own agent printed and how it ended, when [`AgentOnTarget`] ran it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetAgentRun {
    /// The agent's exit status; `None` when it was ended by a signal.
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// A target's own agent, run through the target's shell.
#[async_trait::async_trait]
pub trait AgentOnTarget: Send + Sync {
    /// Run the target's agent with `args`, bounded by `deadline`.
    async fn run(
        &self,
        args: &[&str],
        deadline: std::time::Duration,
    ) -> Result<TargetAgentRun, String>;
}

/// How a launch mints the id its session's conversation is known by.
#[async_trait::async_trait]
pub trait ConversationIdAdapter: Send + Sync + fmt::Debug {
    /// The name a spec's `coding_agent.conversation.adapter` names it by.
    fn name(&self) -> &str;

    /// Mint one conversation id, within `mint.deadline`.
    async fn mint(&self, mint: ConversationMint<'_>) -> Result<String, ConversationMintError>;

    /// Mint one conversation id through a target's shell, within `deadline`.
    async fn mint_on_target(
        &self,
        agent: &dyn AgentOnTarget,
        deadline: std::time::Duration,
    ) -> Result<String, ConversationMintError>;
}

/// The launch adapters of a build, looked up by the name a spec declares. The implementation's
/// `LaunchAdapters` implements this port (#flat-t4 18).
pub trait LaunchAdapterRegistry: Send + Sync + fmt::Debug {
    /// The models adapter registered as `name`.
    fn models(&self, name: &str) -> Option<Arc<dyn ModelsAdapter>>;
    /// The resume-token adapter registered as `name`.
    fn resume_token(&self, name: &str) -> Option<Arc<dyn ResumeTokenAdapter>>;
    /// The conversation-id adapter registered as `name`.
    fn conversation_id(&self, name: &str) -> Option<Arc<dyn ConversationIdAdapter>>;
    /// The registered conversation-id adapters' names, in order.
    fn conversation_id_names(&self) -> Vec<String>;
    /// The registered models adapters' names, in order.
    fn models_names(&self) -> Vec<String>;
    /// The registered resume-token adapters' names, in order.
    fn resume_token_names(&self) -> Vec<String>;
}

/// What one ACP launch hands its hooks adapter, before the agent is spawned.
pub struct AcpHooksLaunch<'a> {
    /// The filesystem the adapter's hooks read and write through.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The command about to be spawned.
    pub command: &'a mut AcpAgentCommand,
    /// The provider route the launch runs on; `None` for the vendor's own login.
    pub route: Option<&'a HarnessRoute>,
    /// The launch's resolved deps' binaries, by tool id.
    pub deps: &'a BTreeMap<String, PathBuf>,
}

/// Brackets one `session/new` (or `session/load`) of a driver whose hooks need to know which
/// request is opening.
#[async_trait::async_trait]
pub trait AcpOpenScope: Send + Sync {
    /// Before the open: the session directory of the request it serves.
    async fn begin_open(&self, session_dir: Option<PathBuf>);
    /// After the open: the hooks' own failure during it, if any.
    async fn end_open(&self) -> Option<BackendError>;
}

/// The hooks one launch's driver runs with.
pub struct PreparedAcpHooks {
    /// What the driver calls around a session.
    pub hooks: Arc<dyn AcpAgentHooks>,
    /// How a backend brackets each open for these hooks; `None` for hooks that need no bracket.
    pub opens: Option<Arc<dyn AcpOpenScope>>,
}

/// One ACP agent's runtime behaviour around the shared driver.
pub trait AcpHooksAdapter: Send + Sync + fmt::Debug {
    /// The name a spec's `coding_agent.acp.hooks_adapter` names it by.
    fn name(&self) -> &str;

    /// Prepare `launch`'s command and the hooks its driver runs with.
    fn prepare(&self, launch: AcpHooksLaunch<'_>) -> Result<PreparedAcpHooks, BackendError>;
}

/// The ACP hooks adapters of a build, looked up by the name a spec declares. The
/// implementation's `AcpHooksAdapters` implements this port (#flat-t4 18).
pub trait AcpHooksRegistry: Send + Sync + fmt::Debug {
    /// The adapter registered as `name`.
    fn get(&self, name: &str) -> Option<Arc<dyn AcpHooksAdapter>>;
    /// Whether an adapter is registered as `name`.
    fn contains(&self, name: &str) -> bool;
    /// The registered names, in order.
    fn names(&self) -> Vec<String>;
}

/// The MCP server one turn registers with its agent (`tddy-tools --mcp`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessMcpServer {
    /// The server's name in the registration (`tddy-tools`).
    pub name: String,
    pub command: PathBuf,
    pub args: Vec<String>,
    /// The server's `env` block; omitted from the registration when empty.
    pub env: BTreeMap<String, String>,
    /// The directory an inline registration starts the server in (`cwd`); none when `None`.
    pub cwd: Option<PathBuf>,
}

/// What one headless turn is launched with: the template's parameters and the slots' inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlessTurn {
    pub prompt: String,
    pub model: Option<String>,
    /// The agent's own session: `Fresh` names a new one, `Resume` continues one; `None` names none
    /// (a conversation's first turn).
    pub session: Option<SessionMode>,
    /// The template's `permission_mode` (`plan`, `acceptEdits`); `None` leaves the agent's default.
    pub permission_mode: Option<String>,
    /// Passed with the spec's `append_system_prompt` flag; `None` adds no flag.
    pub append_system_prompt_file: Option<PathBuf>,
    /// Pre-approved tools, in order.
    pub allowed_tools: Vec<String>,
    /// Withdrawn tools, in order.
    pub denied_tools: Vec<String>,
    /// The MCP tool the agent asks before anything not pre-approved.
    pub permission_prompt_tool: Option<String>,
    /// The tool server to register; `None` registers none.
    pub mcp_server: Option<HeadlessMcpServer>,
    /// The agent's working directory.
    pub workdir: PathBuf,
    /// Where the turn's registration files (the MCP config) are written.
    pub scratch_dir: PathBuf,
    /// Agent-specific template parameters, bound as `{name}` (and testable by `When`): what one
    /// agent's argv needs and the generic fields above do not name — Cursor's `force`, Codex's
    /// `sandbox_mode`. Added by the 2026-10-31 amendment (#798's red phase).
    pub params: BTreeMap<String, String>,
    /// A provider route's argv (`-c model_provider=…`, `-m …`), bound as the list `route_args` for
    /// a `{ splice: route_args }` item. Empty when the turn runs on no route.
    pub route_args: Vec<String>,
}

/// One rendered headless turn: what to spawn, what to write first, and how to read it.
#[derive(Clone)]
pub struct HeadlessInvocation {
    /// The resolved binary (`{binary}`).
    pub program: PathBuf,
    /// The rendered argv after the program.
    pub argv: Vec<String>,
    /// The spec's `headless.env`, set on the child on top of what the consumer passes.
    pub env: Vec<(String, String)>,
    /// Files the slots render (the MCP config), written before the spawn.
    pub files: Vec<(PathBuf, Vec<u8>)>,
    /// The adapter the spec names, which reads the child's stdout.
    pub adapter: Arc<dyn StreamAdapter>,
    /// The spec's `headless.exit_ok_if_structured`, handed to [`StreamAdapter::exit_ok`].
    pub exit_ok_if_structured: bool,
}

impl fmt::Debug for HeadlessInvocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeadlessInvocation")
            .field("program", &self.program)
            .field("argv", &self.argv)
            .field("env", &self.env)
            .field(
                "files",
                &self.files.iter().map(|(path, _)| path).collect::<Vec<_>>(),
            )
            .field("adapter", &self.adapter.name())
            .field("exit_ok_if_structured", &self.exit_ok_if_structured)
            .finish()
    }
}

/// Renders an agent's headless turns from its declaration.
pub trait HeadlessRenderer: Send + Sync + fmt::Debug {
    /// The agent's id (`claude`).
    fn agent_id(&self) -> &str;

    /// The tool server this agent registers when its consumer names no other: its `tddy-tools` dep
    /// with `--mcp`. `None` when the agent has no such dep.
    fn tool_server(&self) -> Option<HeadlessMcpServer>;

    /// `turn` rendered: the agent's `coding_agent.headless.argv` with `turn`'s parameters and its
    /// slots, the files those slots write, and the adapter its output is read through.
    ///
    /// Binds `prompt`, `model`, `session_id`, `resume`, `permission_mode`, `workdir`, every entry of
    /// `params`, and the lists `slots` and `route_args`. The MCP slot is `headless.mcp` when the
    /// spec sets one, else the agent's `coding_agent.mcp`.
    fn render(&self, turn: &HeadlessTurn) -> Result<HeadlessInvocation, BackendError>;
}

// --- The protocol a workflow turn runs with (`#agent-tools 15/19`) -----------------------------
//
// What one headless agent's workflow turn needs beyond its argv, declared as the spec's
// `coding_agent.headless` fields and read by `backend::SpecHeadlessBackend`. The types live here,
// beside the port, and `tddy-coding-agent-specs` re-exports them for its `HeadlessSection`: the specs
// crate depends on this one, so the reverse edge would be a cycle. Each is named after what it
// does, never after an agent.

/// How a workflow turn hands the agent its system prompt (`headless.system_prompt`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemPromptDelivery {
    /// As a file, through the spec's `append_system_prompt` slot (Claude's
    /// `--append-system-prompt-file`); an inline prompt is written to a temp file the turn removes.
    Flag,
    /// In front of the prompt, separated by a blank line (Cursor, Codex, Oz).
    #[default]
    Prepend,
}

/// The template params a workflow turn binds by its goal's hints (`headless.goal_params`). Bound in
/// this order, a later map overriding an earlier one's name: `always`, then `plan_mode` for a goal
/// in the agent's plan mode, then `read_only_plan` for one that is also read-only, then
/// `accept_edits` for a goal that accepts edits. A param named `permission_mode` fills the
/// template's `{permission_mode}`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoalParams {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub always: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plan_mode: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub read_only_plan: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub accept_edits: BTreeMap<String, String>,
}

impl GoalParams {
    /// The params a goal with `hints` binds.
    pub fn bind(&self, hints: &tddy_workflow::GoalHints) -> BTreeMap<String, String> {
        use tddy_workflow::PermissionHint;
        let read_only = hints.permission == PermissionHint::ReadOnly;
        let accepts_edits = hints.permission == PermissionHint::AcceptEdits;
        let layers = [
            (true, &self.always),
            (hints.agent_cli_plan_mode, &self.plan_mode),
            (hints.agent_cli_plan_mode && read_only, &self.read_only_plan),
            (accepts_edits, &self.accept_edits),
        ];
        let mut bound = BTreeMap::new();
        for (applies, params) in layers {
            if applies {
                bound.extend(params.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
        bound
    }
}

/// Whether a provider route's argv replaces the request's model (`headless.route_model`), written
/// as `{ kind: kept }`, `{ kind: replaced }` or `{ kind: replaced_if_route_has, flag: --model }`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum RouteModel {
    /// The turn keeps its model, routed or not.
    #[default]
    Kept,
    /// A routed turn names no model: the route's argv carries it (Codex's `-m`).
    Replaced,
    /// A routed turn names no model when the route's argv carries `flag` (Claude's `--model`).
    ReplacedIfRouteHas { flag: String },
}

impl RouteModel {
    /// The model a turn requesting `model` runs with, on a route whose argv is `route_args`
    /// (empty when the turn is not routed).
    pub fn model_for(&self, model: Option<String>, route_args: &[String]) -> Option<String> {
        match self {
            Self::Kept => model,
            Self::Replaced if route_args.is_empty() => model,
            Self::Replaced => None,
            Self::ReplacedIfRouteHas { flag } if route_args.iter().any(|arg| arg == flag) => None,
            Self::ReplacedIfRouteHas { .. } => model,
        }
    }
}

/// Who names a fresh session's id (`headless.fresh_session`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreshSession {
    /// The caller's id is passed (`--session-id <id>`).
    Caller,
    /// The agent mints its own, which the turn reads off its stream.
    #[default]
    Agent,
}

/// Where a workflow turn's registration files are written (`headless.scratch`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScratchDir {
    /// The session directory, never the worktree: the registration can carry a credential.
    #[default]
    SessionDir,
    /// The working directory, for a slot that writes under it (Cursor's `.cursor/mcp.json`).
    Workdir,
}

/// Everything a workflow turn of one headless agent is run with beyond its argv.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeadlessProtocol {
    pub system_prompt: SystemPromptDelivery,
    pub goal_params: GoalParams,
    /// The approval tool (`mcp__tddy-tools__approval_prompt`) is bound when the tool server is.
    pub approval_tool: bool,
    /// The workflow registers the agent's tool server (`HeadlessRenderer::tool_server`).
    pub workflow_mcp: bool,
    pub route_model: RouteModel,
    pub fresh_session: FreshSession,
    pub scratch: ScratchDir,
}

/// The values a spec's `headless.env` may name: `{session_dir}` and `{self_exe}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvTemplate {
    /// The request's session directory; `None` refuses a value naming `{session_dir}`.
    pub session_dir: Option<PathBuf>,
    /// This process's own executable (Codex's `BROWSER` re-exec).
    pub self_exe: PathBuf,
}

/// `env` with `{session_dir}` and `{self_exe}` in its values replaced by `template`'s. Refused,
/// naming the variable, when a value names `{session_dir}` and the request has none — never set
/// with the placeholder left in.
pub fn render_env(
    env: &[(String, String)],
    template: &EnvTemplate,
) -> Result<Vec<(String, String)>, BackendError> {
    env.iter()
        .map(|(name, value)| {
            let value = if value.contains("{session_dir}") {
                let session_dir = template.session_dir.as_ref().ok_or_else(|| {
                    BackendError::InvocationFailed(format!(
                        "headless env {name} names {{session_dir}}, and the request has no session directory"
                    ))
                })?;
                value.replace("{session_dir}", &session_dir.to_string_lossy())
            } else {
                value.clone()
            };
            Ok((
                name.clone(),
                value.replace("{self_exe}", &template.self_exe.to_string_lossy()),
            ))
        })
        .collect()
}

/// How a spec lists its agent's models (`coding_agent.models.list_command` + `adapter`), rendered
/// with the spec-resolved binary.
#[derive(Clone)]
pub struct HeadlessModelListing {
    pub program: PathBuf,
    pub argv: Vec<String>,
    pub adapter: Arc<dyn crate::api::adapters::ModelsAdapter>,
    /// What the listing is started with on top of the base set (`crate::agent_env`): the values
    /// the spec's `coding_agent.pass_env` names (`#agent-tools 28/28`).
    pub env: Vec<(String, String)>,
}

impl fmt::Debug for HeadlessModelListing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HeadlessModelListing")
            .field("program", &self.program)
            .field("argv", &self.argv)
            .field("adapter", &self.adapter.name())
            .field(
                "env",
                &self.env.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            )
            .finish()
    }
}
