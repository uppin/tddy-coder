# tddy-coding-subagent — architecture

A **coding agent** (Claude Code over `claude-agent-acp`, Codex over `codex-acp`, OpenCode over
`opencode acp`) as a session subagent: a `tddy_discovery::subagent::SubagentSession` the daemon's
conversation table drives exactly like a model definition's loop. Product behaviour:
[Session agent roster § Coding agents](../../../docs/ft/daemon/session-agent-roster.md#coding-agents).

What a host names without running an agent is the crate's interface, `tddy-coding-subagent/api`: the
launcher port, the values of a launch, what is read from an agent's spec (catalog, transports,
confinement) and the ports `ApprovalRouting`, `PermissionParking`, `CodingAgentConversation` and
`CodingAgentSessions`. The files of a headless conversation are the deep module
`tddy-coding-subagent/headless-files`, behind the port `HeadlessConversationFiles`. Other deep modules
name the interface only; wiring names the implementations, and installs `ApprovalRoutes`,
`DrivenCodingAgentSessions` and `FsHeadlessConversationFiles`.

The crate names `tddy-discovery/api` for the `SubagentSession` trait and outcome types, and
`tddy-agent-backend/api` for the `ConversationDriver` port, the ACP values and the launch hooks; it
depends on neither implementation. Whoever starts an agent spawns and opens its driver and hands the
session the conversation. It knows nothing about the daemon: who the session's user
is, which route applies and how a process becomes that user are the **launcher's** answers, which
the daemon implements (`tddy-session-lifecycle::coding_agent_launcher`).

## Modules

| Module | Role |
|---|---|
| `api::catalog` | `CodingAgentDef { name, label, harness, model, provider_account }` read from the host's specs through the `CodingAgents` port (`coding_agent_defs_from(registry, profiles, allowed)`; the caller reads the profiles): a harness profile on an agent the registry declares with a transport, then a bare `allowed_agents` id the registry declares an ACP agent, on that spec's default model; profiles first, a profile shadows an allowed id of the same name, an undeclared harness is never offered. |
| `api::confinement` | `confinement_of_spec(spec)` — `WithdrawsNativeTools` or `CannotWithdraw`, from the spec's ACP deny slot (`tool_deny: unsupported` is `CannotWithdraw`); `refuse_unless_registry_confinable(registry, harness, managed)` is the one refusal attach and the headless launch use — it refuses a headless agent (a headless flag for its own tools is not an ACP withdrawal) and an undeclared harness too; `refuse_unless_spec_confinable(spec, managed, confinable)` is the ACP launch's; `confinable_acp_agents(registry)` names the alternatives a refusal offers. The crate names no agent (`tests/no_agent_names.rs`); `OPENCODE_CONFIG_CONTENT` stays for the inline route. `CodingAgentLauncher::session_meta_for(launch)` is the ACP `_meta` the session opens with — a required method, answered from the specs the launcher holds |
| `api::launcher` | `CodingAgentLauncher` port and `CodingAgentLaunch` (def, session id/user/token, worktree, managed); `LaunchedAgent { transport, hooks: PreparedAcpHooks }` and `no_launch_hooks()` |
| `session::driven_sessions` | `DrivenCodingAgentSessions` — `CodingAgentSessions` over the `ConversationDrivers` it is given; each ACP conversation gets one `ParkedPermissions`, shared by the driver and the session |
| `permissions` | `DenyAndRecord` — the ACP `PermissionHandler` that rejects every request and records it for the turn's messages |
| `session` | `CodingAgentSession` — one `dyn ConversationDriver` per conversation: over ACP one agent process, headless one CLI invocation per turn |
| `api::transports` | `transport_of_spec(spec)` (`Acp` for a `coding_agent.acp` section, `Headless` for a `coding_agent.headless` one, `None` for PTY-only), `permission_policy_of_spec(spec)` (`AsksCaller` for ACP; a headless agent's `headless.permission_policy`, `None` when it declares none), `transport_and_policy_wire_of_spec` — the catalog row's `transport` / `permission_policy` spellings. |
| `approval_routes` | `ApprovalRoutes` — the daemon's map of headless conversations to the launch that owns them and the `ParkedPermissions` their approvals park on |
| `parked_permissions` | `ParkedPermissions` — the agent's permission requests, parked oldest first until answered; `answer` (the main agent's), `answer_recording(answer, by)` (first answer wins, a later one refused naming who answered), `defer_to_user`, `cancel_request`, `cancel_pending` |
| `user_permission_answers` | `PermissionAnswering` for `ParkedPermissions` — the handle the daemon answers a deferred request through. The trait and `AnsweredBy { MainAgent, User(login) }` live in `tddy_discovery::subagent` and are re-exported here |
| `permission_records` (private) | the `AcpUpdate::ToolCallRecord`s a request leaves on the update stream: pending while deferred to the user, completed with `{answeredBy, optionId}` or `{answeredBy, cancelled: true}` once answered |

## The launcher port

```rust
trait CodingAgentLauncher {
    async fn command_for(&self, launch) -> Result<AcpAgentCommand, SubagentError>;   // driver spawns it
    async fn launch_transport(&self, launch) -> Result<AgentTransport, SubagentError>;
    async fn launch_agent(&self, launch) -> Result<LaunchedAgent, SubagentError>;     // production path; default: transport + no_launch_hooks()
    async fn session_meta_for(&self, launch) -> Result<Option<Map>, SubagentError>;   // required
    async fn mcp_servers_for(&self, launch) -> Result<Vec<McpServerSpec>, SubagentError>;
    async fn headless_command_for(&self, launch) -> Result<HeadlessCommand, SubagentError>; // default: refused
}
enum AgentTransport { Command(AcpAgentCommand), Stream(UnixStream) }
```

`launch_agent` is what the daemon opens an ACP conversation through: the transport plus the hooks
the agent's declared `coding_agent.acp.hooks_adapter` prepared. The caller spawns the `AcpDriver`
with `hooks.hooks`, opens it with `tddy_agent_backend::open_acp_conversation(driver, open, &hooks)`
(which brackets the open with `hooks.opens`, handed the open's `cwd`; a login failure during the open
is the error reported in place of the session error), and passes the conversation to
`CodingAgentSession::with_conversation(conversation, permissions, model, Some(hooks))`, which holds
the hooks for exactly the session's lifetime. `permissions` is the handle the driver asks.

`launch_transport` returns either a command the ACP driver spawns itself (the daemon's own user,
or a privileged daemon behind `setpriv`) or an already-connected stream (a relayed spawn through
`tddy-supervisor`), which the driver serves with `AcpDriver::spawn_over`. `mcp_servers_for` is asked
**before** the transport, so a refusal never starts a process; a managed launch gets
`[tddy-tools --mcp]` (`TDDY_TOOLS_SERVER`, `TDDY_TOOLS_MCP_ARG`), an unmanaged one none.

## Confinement per harness

| Harness | Mechanism | Managed sessions |
|---|---|---|
| `claude-acp` | `session/new` `_meta.claudeCode.options.disallowedTools` = Read, Write, Edit, MultiEdit, NotebookEdit, Bash, BashOutput, KillShell, Glob, Grep, LS | allowed |
| `opencode` | inline `OPENCODE_CONFIG_CONTENT` `{"tools": {bash, read, write, edit, patch, glob, grep, list: false}}`, merged over the route's config | allowed |
| `codex-acp` | sandbox modes only, no tool withdrawal | refused at attach and at launch |

Both withdrawal mechanisms follow each adapter's documentation. That the `_meta` reaches
`session/new` is tested against `tddy-acp-stub`; neither has been verified against a live
`claude-agent-acp` or OpenCode.

## The session

`CodingAgentSession::with_conversation` takes a conversation its caller has opened: for ACP, one
session (`OpenSession { cwd, mcp_servers, meta }`) with the model selected. Per turn:

- `take_turn` sends one `session/prompt` and maps the ACP stop reason to `StopReason`;
- `describe_turn` turns the turn's ACP tool calls into one `MessageDescriptor` each (ids from
  `MessageId::from_ordinal`, previews from `tddy_discovery::subagent::preview_of`), plus one
  `is_error` descriptor per permission `DenyAndRecord` refused;
- loop-only request options (`maxTurns`, `yieldConditions`, `fromMessageId`, `correction`,
  `replacement`) are refused with `SubagentError::unsupported_by_coding_agent(option)`;
- dropping the session stops the agent process.

A turn that answers a pending request as the main agent delivers the answer **before** it takes the
in-flight slot. When a turn already holds the slot — a request deferred to the user keeps its turn
open until it is answered — the answer is delivered anyway and the call is refused at once
(`answer_delivered_while_held`), since waiting behind the turn it releases would never return. A
deferral (`TurnRequest::deferring_permission_to_user`) is accepted only for the pending request it
names: the turn records the request as deferred, streams its pending record, and waits in `settle`
for either side's answer, recording that answer when it is given. `permission_answerer()` exposes the
session's `ParkedPermissions` as `dyn PermissionAnswering`, so the daemon answers without the
conversation's lock.

`cancel_handle()` returns a `CancelHandle` that sends `session/cancel` (the turn ends `cancelled`).
`turn_canceller()` hands it out as `dyn TurnCancelling`, which the daemon's conversation table
captures beside the boxed session when the conversation opens, so a `keep_conversation` cancel
(`subagent_cancel`) reaches a turn that holds the session's lock and the conversation stays open. A
turn a cancel drove to its end is parked for a resume, as before; a **new prompt** after it closes
that turn into the history (`close_cancelled_turn`) and begins the next one instead of being refused
as "the previous turn is still open". `subagent_end` and a detach still close the conversation,
which drops the session and stops the process.

`PermissionRequestView.tool_call.kind` is the request's ACP tool kind (`PermissionRequest.kind`, by
its wire name), `other` when the agent named none.

In `tddy-coding-subagent/headless-files`, `claim_headless_conversation_dir_on(fs, dir, daemon_instance_id)` creates a headless
conversation's directory tagged with the creating daemon (`daemon-instance`), and
`sweep_headless_dirs_on(fs, tddy_data_dir, daemon_instance_id)` removes every
`headless/<conversation>/` tagged with that id, leaving another daemon's and untagged ones alone; a
missing `headless/` is not an error. The sweep isolates its entries from one another: a conversation
whose owner file cannot be read, or whose recorded files or directory cannot be removed, is logged at
`warn` and skipped — it is not reported as swept — and the sweep goes on to the remaining
conversations. Only a failure to read `headless/` itself (other than not existing) is returned.

## Headless sessions

`CodingAgentSession::over(conversation, model)` holds a headless conversation with a permission handle
of its own. `tddy-session-agents` asks `CodingAgentSessions::headless` for one over
the launcher's `headless_command_for` when the host spec of `def.harness` declares a headless transport
(`transport_of_spec`). Turns, outcome mapping and transcript recording are the ACP session's.
`permission_parking()` returns the session's `ParkedPermissions`, which the opener registers in
`ApprovalRoutes` (`register_permissions`) so a headless claude's approval parks where the yield
machinery of `#coagents` 3/8 reads it.

## Approval routes

`ApprovalRoutes` (shared `Arc` between the launcher, the conversation open/close paths and the
exec-tool handler) keys a route by conversation id:

- `register_launch(conversation, session_id, session_token)` — at launch, the session and the
  credential minted for the agent's `tddy-tools` (`SESSION_TOKEN_ENV`). The minted token carries no
  conversation claim, so the binding is made here.
- `register_permissions(conversation, permissions)` — once the session is open.
- `request(conversation, session_id, session_token, tool, input)` — refused (`Err`) unless the route
  has both halves and both credentials match (constant-time); otherwise parks an `allow` / `reject`
  request and waits up to 60 s (`with_timeout`). A timeout, a cancel or a dropped caller (a `Parking`
  guard, `ParkedPermissions::cancel_request`) is `Ok(false)`.
- `remove(conversation)` — on close; cancels anything still parked.

## Testing

The suites that drive a real ACP or headless driver run in `whole/wiring-tests`, which may depend on
the `tddy-agent-backend` implementation.
