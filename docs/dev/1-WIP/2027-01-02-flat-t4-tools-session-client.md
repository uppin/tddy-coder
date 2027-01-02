# flat-t4 n69b: tddy-tools owns its agent roster and is given the session tool client (#flat-t4 69b)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-tools` stops naming `tddy-discovery` and `tddy-session-tool-client`. It names their interfaces, and its program hands it the client and the
  runner of the agents defined in this process.
- The roster and the conversation runtime, which only `tddy-tools` uses, move into it.
- MCP tools, CLI commands, wire payloads, the roster's behaviour and error texts stay as they are.

## Rows cut

| Row | From | To |
|---|---|---|
| P374 | `tddy-tools` | `tddy-discovery` |
| P380 | `tddy-tools` | `tddy-session-tool-client` |

## What was verified on `a567c9923`

**P374.** `tddy_discovery::roster` and `tddy_discovery::subagent_runtime` are used in code by `tddy-tools`, by `tddy-tools-cli/src/main.rs` (324, 446, 457), and by one test,
`packages/tddy-daemon-rpc/whole/wiring-tests/tests/roster_stream_over_daemon_http_integration.rs`. `tddy-sandbox-app` and `tddy-session-agents` name them in comments only.
Nothing else in `tddy-discovery` uses them, except `subagent.rs`, which uses `ProviderQueue` and `ProviderAdmission`.

| Used by `tddy-tools` | Treatment |
|---|---|
| `roster::*` (also as `tddy_tools::session_agents`), `subagent_runtime::*` except the provider queue | move here (§ 3) |
| `subagent::{SubagentConfig, SubagentRegistry}`, `subagent_runtime::ProviderQueue` in `mcp_primitives.rs` 102-145 and 254-274, `server/subagent_tools.rs` 149-160 | port `DefinedAgents` (§ 2) |
| `subagent::{CodebaseAccess, SubagentSession, SubagentError, TurnRequest, MessageId, PermissionAnswer, PromptOutcome, StopReason, Replacement, YieldCondition, ResetTarget, WorktreeReset, WorktreeResetPort, SyncAnswer, WorktreeSync, WorktreeSyncPort, FileCounts, LineCounts, validate_replacement, resolve_replaced_tools_for_defs, refuse_blank_system_prompt, normalize_replaced_tools, validate_yield_conditions}` and the turn bounds | already in `tddy_discovery_api::api::subagent` |
| `agent_def::{SpecializedAgentDef, SubagentTool}`, `openai::TokenUsage` | `tddy_discovery_api::api::{agent_def, openai}` |

**P380.** `tddy-tools/src/lib.rs:50` re-exports the client whole. In code:

| File of `packages/tddy-tools/src/` | Uses |
|---|---|
| `server.rs` 172, 588, 589, 978, 981 | `detect_session_tool_transport`, `APPROVAL_CLIENT_BOUND`, `request_approval`, `dispatch_conversation_tool`, `dispatch_session_tool` |
| `mcp_primitives.rs` 43, 79, 86 | `detect_session_tool_transport`, `dispatch_conversation_tool`, `dispatch_session_tool` |
| `action_tools.rs` 96, 119, 128; `send_cli.rs` 72; `monitor_cli.rs` 326 | `dispatch_session_tool` |
| `exec_tool_admission.rs` 20, 49 | `SessionExecToolAnswer`, `session_exec_tool_answer` |
| `subagent_end.rs` 10; `subagent_diff.rs` 10; `subagent_pull.rs` 6; `worktree_reset_port.rs` 6; `worktree_sync_port.rs` 8 | `conversation_worktree`, `ConversationWorktreeOp`; `diff_conversation_worktree`; `pull_conversation_range`; `reset_conversation_worktree`; `sync_conversation_worktree` |
| `notify_cli.rs` 230; `session_hook/transport.rs` 80 | `connect_sandbox_ipc` |

`FacilitatingDaemon`, `SessionToolTransport`, `SessionToolEnvelope`, `ConversationWorktreeOp`, `SessionExecToolAnswer` and `APPROVAL_CLIENT_BOUND` are in the client's interface already.

## Boundaries

- Edges gained by `tddy-tools`, all allowed: `tddy-discovery/api`, `tddy-session-tool-client/api`, `tddy-sandbox/api` (interfaces); `tddy-discovery/roster-seed`,
  `tddy-agent-backend/spawn-env`, `tddy-changeset/format` (libraries).
- `tddy-tools-cli` (wiring) keeps both implementations, and `tddy-tools/whole` (tests only) gains them. The wiring tests of `tddy-daemon-rpc` gain `tddy-tools`; they keep `tddy-discovery`, which two other suites use.
- No new crate, part, external crate, allowlist row or re-export. The re-exports `session_tool_client` and `session_agents` of `tddy-tools/src/lib.rs` go; `session_agents` becomes its own module at the same path.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, `tddy-session-agents`, `tddy-daemon`.
- P372 stays. P373 is the sibling node 69a.
- **Shared with the daemon-rpc planner (P123, P133):** `packages/tddy-daemon-rpc/whole/wiring-tests/tests/roster_stream_over_daemon_http_integration.rs` (two `use` lines and the install call) and that
  part's `BUILD.bazel` and `Cargo.toml` (one dependency line each). Nothing else of `tddy-daemon-rpc`.

### Size

`tools/flat-dependencies/lines.py`: `tddy-tools` is 7,161 production and 7,480 test lines. It gains about 1,700 and 680, loses 1,280 test lines to the other suites, and ends near 8,900 and 6,900.
That is under the limit of 10,000 and just under the mark of 9,000: if it passes 9,000, say so in the PR. `tddy-discovery` falls from 4,487 to about 2,800.

## Placement

**Streak:** `#flat-t4`, node 69b (with n61b)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/tools-session-client`

## Dependencies

None on an API. Files shared with the sibling 69a (`feature/flat-t4/tools-core`): in `packages/tddy-tools/` `src/server.rs`, `src/mcp_primitives.rs`, `src/action_tools.rs`, `src/lib.rs`, `BUILD.bazel`, `Cargo.toml`,
`whole/BUILD.bazel`, `whole/Cargo.toml`; and `packages/tddy-tools-cli/src/main.rs`, `Cargo.lock`. Different lines: whichever lands second rebases.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `tools/flat-dependencies/allowlist/P374.json` and `P380.json` are deleted.
- [x] `//tools/flat-dependencies:all` with the rows gone: `guard_test` fails on exactly these two edges, in the crate and its test targets (39 lines
  each). `api_diamond_wiring_test`, `api_unit_tests_test` and `lines_test` pass.
- No stubs are pushed.

## Green wave

Can start now; better after 69a, so that one builder holds `server.rs` at a time.

## Plan

### 1. The session tool client as a port

In `packages/tddy-session-tool-client/api/`, new `session_tool_client.rs` (the target gains the crate `serde_json`):

```rust
/// A conversation's worktree, as its daemon answers for it. Each answer is the daemon's JSON, or an error in the same shape.
#[async_trait]
pub trait ConversationWorktrees: Send + Sync {
    async fn conversation_worktree(&self, conversation_id: &str, op: ConversationWorktreeOp) -> String;
    async fn sync_conversation_worktree(&self, conversation_id: &str) -> String;
    async fn reset_conversation_worktree(&self, conversation_id: &str, commit: Option<&str>) -> String;
    async fn diff_conversation_worktree(&self, conversation_id: &str, from: Option<&str>, to: Option<&str>) -> String;
    async fn pull_conversation_range(&self, conversation_id: &str, from: Option<&str>, to: Option<&str>, already_pulled: &[String]) -> String;
}

/// What a session's process asks its daemon for: tool calls, approvals, and the exec tools it may be offered.
#[async_trait]
pub trait SessionToolClient: FacilitatingDaemon + ConversationWorktrees {
    async fn dispatch_session_tool(&self, tool_name: &str, args: serde_json::Value) -> String;
    async fn dispatch_conversation_tool(&self, conversation_id: &str, tool_name: &str, args: serde_json::Value) -> String;
    async fn session_exec_tool_answer(&self) -> SessionExecToolAnswer;
    async fn request_approval(&self, conversation_id: &str, tool_name: &str, input: &serde_json::Value) -> Result<bool, String>;
}
```

The methods have the signatures of the client's free functions. The existing `SessionToolFacilitatingDaemon` implements both by calling them; the functions stay, for the client's own callers and tests.
`connect_sandbox_ipc(socket)` becomes `connect(&SessionToolTransport::SandboxIpc { socket_path })`, which is the same call and an empty envelope.

### 2. The agents defined in this process, as a port

New `packages/tddy-discovery/api/subagent/defined_agents.rs`:

```rust
/// What the caller of a defined agent's conversation supplies, that the definition cannot.
pub struct DefinedAgentConversation {
    pub access: CodebaseAccess,
    /// Replaces the definition's own prompt for this conversation.
    pub system_prompt: Option<String>,
    pub worktree_reset: Option<Arc<dyn WorktreeResetPort>>,
    pub worktree_sync: Option<Arc<dyn WorktreeSyncPort>>,
}

/// Opens conversations with agents whose turn loop runs in this process.
pub trait DefinedAgents: Send + Sync {
    fn open(&self, def: SpecializedAgentDef, conversation: DefinedAgentConversation) -> Result<Box<dyn SubagentSession>, SubagentError>;
}
```

Implemented by `pub struct QueuedDefinedAgents` (`Default`), new `packages/tddy-discovery/src/subagent/defined_agents.rs`: it holds the one `ProviderQueue` of the process, builds the `SubagentConfig` with it and calls
`SubagentRegistry::from_defs(vec![def]).create(&name, config)`. The registry and its suites are unchanged. `provider_queue()` leaves `mcp_primitives.rs`, and `subagent_config_from_env` and
`subagent_config_for_conversation` return a `DefinedAgentConversation`.

### 3. Hand moves

12 source files, under 15.

| From `packages/tddy-discovery/src/` | To |
|---|---|
| `roster.rs` | `packages/tddy-tools/src/session_agents.rs` |
| `roster/{conversation,registry,roster_seed,seed,stream}.rs` | `packages/tddy-tools/src/session_agents/`, same names |
| `roster/link.rs` | replaced by § 4; deleted |
| `subagent_runtime.rs`, without the provider queue | `packages/tddy-tools/src/subagent_runtime.rs` |
| `subagent_runtime/provider_queue.rs` | `packages/tddy-discovery/src/provider_queue.rs`; `subagent.rs` 592, 631, 925, 1174, 1240, 1801 change path |

`crate::{subagent, agent_def, openai}` becomes `tddy_discovery_api::api::{…}`, `crate::roster` becomes `crate::session_agents`, and `super::link::installed_facilitating_daemon()` becomes
`crate::session_ports::session_tool_client()`. The log targets `tddy_discovery::roster` (13) and `tddy_discovery::subagent_runtime` (2) become `tddy_tools::session_agents` and `tddy_tools::subagent_runtime`.
Remove from `tddy-discovery` the dependencies this leaves unused (`roster-seed`, `tddy-sandbox/api`, `tddy-session-tool-client/api`, `tddy-changeset/format` are candidates).

Unit tests that move with their file: the one of `roster_seed.rs` and the 14 of `subagent_runtime.rs`, unchanged.

### 4. How `tddy-tools` is given them

New `packages/tddy-tools/src/session_ports.rs`, two slots set once by the program:

```rust
pub struct SessionPortAlreadyInstalled { /* which */ }
pub fn install_session_tool_client(client: Arc<dyn SessionToolClient>) -> Result<(), SessionPortAlreadyInstalled>;
pub fn install_defined_agents(agents: Arc<dyn DefinedAgents>) -> Result<(), SessionPortAlreadyInstalled>;
pub(crate) fn session_tool_client() -> Arc<dyn SessionToolClient>;
pub(crate) fn defined_agents() -> Result<Arc<dyn DefinedAgents>, String>;
```

With no client installed, `session_tool_client()` answers as `NoFacilitatingDaemon` does today: `detect_transport` is `None` with a warning, and every request is the error `no session tool client is installed: the program must
call install_session_tool_client`, in the shape that method's errors have; `session_exec_tool_answer` is `NoTransport`. With no agents installed, opening one is an error that says so. Neither does any work in place of the port.

`tddy-tools-cli/src/main.rs` installs `SessionToolFacilitatingDaemon` and `QueuedDefinedAgents` where line 324 installs the daemon now, and names `tddy_session_tool_client` itself at 314, 319 and 481
(`install_stdio_framing`, `install_room_connector`, `spawn_session_token_renewal`). Lines 446 and 457 read `tddy_tools::session_agents`.

### 5. Suites that move

| From | To | Tests |
|---|---|---|
| `tddy-tools/tests/session_tool_livekit_dispatch.rs`, `session_tool_livekit_room_cache.rs`, `session_tool_streaming_dispatch.rs` | `tddy-session-tool-client/tests/` | 20, 6, 5 |
| `tddy-tools/whole/tests/session_tool_stdio_rpc_dispatch.rs` | stays in `whole`; names `tddy_session_tool_client` | – |
| `tddy-tools/tests/relay_conversation_link_acceptance.rs`, `clone_placement_exec_dispatch_acceptance.rs`, `approval_prompt_deny_paths.rs`, `relay_dispatch_acceptance.rs` | `tddy-tools/whole/tests/` | 1, 1, 3, 2 |
| `tddy-tools/tests/dynamic_tool_router_wiring_acceptance.rs`, `ssh_exec_replaces_refusal.rs`, `subagent_tool_advertisement_acceptance.rs` | `tddy-tools/whole/tests/` | 6, 1, 8 |
| `tddy-tools/src/server.rs`: `mcp_server_omits_replaced_exec_tools_from_its_advertised_catalog`, `mcp_server_keeps_advertising_exec_tools_a_subagent_did_not_replace`, `mcp_server_advertises_the_full_exec_catalog_when_nothing_is_replaced`, with `with_subagent_replacing` | `tddy-tools/whole/tests/replaced_exec_tools_acceptance.rs` | 3 |
| `tddy-discovery/tests/permission_outcome_json_acceptance.rs`, `subagent_provider_queue_visibility.rs`, `subagent_runtime_answer_bypass_acceptance.rs` | `tddy-tools/tests/` | 2, 9, 2 |

The suites that go to `whole` read the transport from the environment, so each installs the real client first, with `let _ = install_session_tool_client(…)` as `relay_conversation_link_acceptance` does today. They need `tddy-stdio` or its
test framing installed only where they did before. `exec_tool_admission_acceptance.rs` and `pr_stack_tool_dispatch_acceptance.rs`, already in `whole`, install it too.

Path changes only: `tddy-discovery/tests/{provider_queue,subagent_provider_admission}.rs`; in `tddy-tools/tests/` `permission_answer_arg_acceptance`, `session_agent_conversation_client_acceptance`,
`session_agent_roster_client_acceptance`, `subagent_cancel_actor_acceptance`, `subagent_cancel_keeps_a_kept_conversation`, `subagent_resume_defer_acceptance`, `subagent_resume_withdrawal_acceptance`; `tddy-tools/src/subagent_end/tests.rs`;
`tddy-tools-cli/tests/subagent_resume_mcp_acceptance.rs` needs none. `remote_mcp_proxy_acceptance` only clears `TDDY_REMOTE_*`, so it stays.
The unit tests `a_system_prompt_for_a_remotely_routed_agent_is_carried_rather_than_refused` (it expects `NO_TRANSPORT`), `a_blank_system_prompt_…` and `call_tool_by_name_…` pass without a client and stay.

No test is lost or renamed.

### Documents

`packages/tddy-discovery/docs/roster-and-subagent-runtime.md` and the code issues `oversized-file-{conversation,registry,roster-stream,subagent-runtime}.md` describe the moved files: they go to `packages/tddy-tools/docs/` with the new paths.
Also re-point `packages/tddy-tools/README.md:65`, `packages/tddy-session-tool-client/README.md:56`, `docs/ft/coder/sandboxed-codebase-mode.md:132,151`, the open records in `docs/dev/todo/` that name a moved file, and the
comments in `tddy-sandbox-app/src/{host_agent,spawn,main}.rs` and `tddy-session-agents/src/service.rs:600`.

## Gates for the builder

Build the test targets of `tddy-tools` (and `whole`), `tddy-tools-cli`, `tddy-discovery`, `tddy-session-tool-client`, `tddy-daemon-rpc/whole/wiring-tests`, `tddy-sandbox-app`, `tddy-session-agents`, and the crates whose tests implement
`FacilitatingDaemon` (`tddy-room-testkit`, `tddy-session-lifecycle/whole/wiring-tests`). Run those of every crate edited, with `//tools/flat-dependencies:all`.

## Decisions

- **P374 and P380 in one PR, P373 in another.** The roster's facilitating daemon is the session tool client: cut apart, P374 would add a slot for it that P380 then replaces, in the same ten files. P373 shares a dozen lines with them and would take this PR from about 60 files to about 100.
- **The roster and the conversation runtime move** instead of getting a port. `tddy-tools` is their only user, and a port for them would be some 30 items wide, most of it state. `tddy-tools` lost them to `tddy-discovery` in `#unbundle` 5 because they used its types; those types are in an interface now.
- **`DefinedAgents` is a new port** rather than an extension of `ModelLoops`: that one has no queue and no worktree reset, and its callers in the daemon need neither. Going through it would also leave `SubagentRegistry` with tests and no caller.
- **The ports are installed once, not passed**, as the facilitating daemon is today. Alternative, parameters through `PermissionServer::new` and the commands, rejected: about 60 test calls and 20 free functions change for no gain.
- **Log targets follow the code.** They name a module path. The one filter in the repository, `sandbox-config.example.yaml:89`, sets both `tddy_tools` and `tddy_discovery`.
- **Hand moves (operator, engine under investigation):** the files of § 3 and the suites of § 5.
- **Self-review of the contract against this document:** two rows, two edges in the guard's output, and every name `tddy-tools` takes from either crate has a treatment above. No part is a cascade, so no follow-up node is cut.
