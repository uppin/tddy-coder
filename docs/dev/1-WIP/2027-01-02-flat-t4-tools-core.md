# flat-t4 n69a: tddy-tools is given the relay and the session actions, and leaves tddy-core (#flat-t4 69a)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-tools` stops naming `tddy-core`. Values and pure rules come from the interface or library that owns them; what acts (the toolcall
  relay client, the session-action engine, the models adapters) is handed to it by its program.
- Commands, MCP tools, wire payloads, exit codes and error texts stay as they are.

## Rows cut

| Row | From | To |
|---|---|---|
| P373 | `tddy-tools` | `tddy-core` |

## What was verified on `a567c9923`

`tddy-core` re-exports `tddy-agent-backend`, `tddy-session-actions`, `tddy-toolcall`, `tddy-changeset` and more, so each use is mapped to its owner.

| Used in `packages/tddy-tools/` | Names | Treatment |
|---|---|---|
| `src/mcp_primitives.rs` | `env_non_empty` | library `tddy_agent_backend_spawn_env` |
| `src/session_hook.rs` | `parse_hook_event`, `ASK_USER_QUESTION_TOOL` | library `tddy_session_activity_rules` (already a dependency) |
| `src/remote_cli.rs` | `default_tddy_data_dir` | `tddy_session_store_api::api::output` |
| `src/cli/changeset_commands.rs` | `read_changeset_on`, `write_changeset_on` | `tddy_changeset_api::api::store` |
| | `ChangesetWorkflow` | library `tddy_changeset_format` |
| | `apply_session_context_merge_on` | moves here (§ 4) |
| `src/list_models.rs` | `BackendModel`, `BackendModels` | `tddy_agent_backend_api::api::backend` |
| | `render_models_json` | moves here (§ 4) |
| | `LaunchAdapters::builtin()` | `LaunchAdapterRegistry`, a parameter (§ 3) |
| `src/session_source.rs`, `tests/session_source_unit.rs` | `SessionPointer`, `SessionPointerOwner`, `read_session_pointer_on`, `SESSION_POINTER_FILENAME` | new library part (§ 2) |
| `src/git_ssh.rs`, `tests/git_ssh_unit.rs` | `SshKeyRequest`, `SshKeyResponse` | `tddy_toolcall_api::api::ssh_key` |
| | `request_ssh_key` | port (§ 1) |
| `src/cli.rs`, `src/cli/relay.rs`, `src/cli/spawn_conversation.rs`, `src/server.rs:836` | `dispatch_toolcall` | port (§ 1) |
| `src/cli.rs` | the 10 client wire structs | move to `tddy-toolcall/api` (§ 4) |
| `src/github_credential.rs` | `request_github_token_from`, `SessionTokenSource` | port (§ 1); its tests go to `whole` (§ 5) |
| `src/restructure_tools.rs`, `src/server.rs:214` | `RESTRUCTURE_TOOL_NAMES`; `restructure_tools_enabled` | `tddy_toolcall_api::api::restructure`; the function moves there (§ 4) |
| `src/session_actions_cli.rs` | `classify_session_actions_exit_code`, `DiscoveryQuery` | `tddy_session_store_api::api::session_actions` |
| | `list_actions_in_session_dir`, `invoke_action_in_session_dir_on` | port (§ 1) |
| `src/action_tools.rs` | `author_prompt`, `extract_manifest_yaml`, `MAX_AUTHOR_ATTEMPTS` | move here (§ 4) |
| | `prevalidate_manifest_yaml` | port (§ 1) |
| `src/server.rs:196` | `session_action_tools_enabled` | moves to `tddy-session-store/api` (§ 4) |
| `src/server.rs:2455-2490` (test) | `install_stdio_framing`, `GithubCredentialHandler`, `ToolcallRpcService` | goes to `whole` (§ 5) |
| `tests/list_models_catalog.rs` | `BackendModels`, and the real `opencode-models` adapter through the library | goes to `whole` (§ 5) |
| `tests/session_action_pipeline_integration.rs` | `tddy_core::session_action_pipeline` only, nothing of `tddy-tools` | goes to `tddy-session-actions/tests` (§ 5) |

`src/lib.rs`, `src/action_tools.rs`, `src/session_actions_cli.rs`, `src/mcp_primitives.rs` and `src/restructure_tools.rs` also name `tddy_core` in comments: re-point them.

## Boundaries

- Edges gained by `tddy-tools`, all allowed: `tddy-agent-backend/api`, `tddy-changeset/api`, `tddy-session-store/api`, `tddy-toolcall/api` (interfaces);
  `tddy-agent-backend/spawn-env`, `tddy-agent-backend/session-pointer` (new), `tddy-changeset/format` (libraries); `tddy-graph` (contract).
- `tddy-tools-cli` (wiring) and `tddy-tools/whole` (tests only) keep `tddy-core`; the rule allows both.
- One new library part, `tddy-agent-backend/session-pointer`. No new external crate, allowlist row, or re-export through `tddy-core`.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`. No file of `tddy-daemon-rpc`, so nothing is shared with P123 or P133.
- P372, P374 and P380 stay. P374 and P380 are the sibling node 69b.

## Placement

**Streak:** `#flat-t4`, node 69a
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/tools-core`

## Dependencies

None on an API; n31b (#1711) has landed. Files shared with the sibling 69b (`feature/flat-t4/tools-session-client`): in `packages/tddy-tools/`
`src/server.rs`, `src/mcp_primitives.rs`, `src/action_tools.rs`, `src/lib.rs`, `BUILD.bazel`,
`Cargo.toml`, `whole/BUILD.bazel`, `whole/Cargo.toml`; and `packages/tddy-tools-cli/src/main.rs`, `Cargo.lock`. Different lines: whichever lands second rebases.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `tools/flat-dependencies/allowlist/P373.json` is deleted.
- [x] `//tools/flat-dependencies:all` with the row gone: `guard_test` fails on exactly this edge, `tddy-tools` → `tddy-core`, in the crate and its
  test targets (39 lines). `api_diamond_wiring_test`, `api_unit_tests_test` and `lines_test` pass.
- No stubs are pushed.

## Green wave

Can start now. First of the two siblings: it touches nothing another lane holds.

## Plan

### 1. Two ports

New `packages/tddy-toolcall/api/client.rs`:

```rust
/// The client half of the toolcall relay: what a `tddy-tools` process asks its session's host.
#[async_trait]
pub trait ToolcallClient: Send + Sync {
    /// Relay `request` (a `"type"`-discriminated wire object) to the listener at `socket_path`.
    async fn dispatch(&self, socket_path: &Path, request: serde_json::Value) -> Result<serde_json::Value, String>;
    /// Ask the host at `socket` to settle the key `request` needs.
    async fn request_ssh_key(&self, socket: Option<&Path>, request: &SshKeyRequest) -> SshKeyResponse;
    /// The GitHub token of the source this process's session names.
    async fn session_github_token(&self) -> Result<String, String>;
}
```

Implemented by `pub struct SocketToolcallClient` with `pub fn new(fs: Arc<dyn Fs>) -> Self`, new `packages/tddy-toolcall/src/toolcall/socket_client.rs`, which calls the existing
`dispatch_toolcall`, `request_ssh_key` and `request_github_token_from_session(&*self.fs)`. Those functions stay: `tddy-tools-cli/src/build_engine.rs`,
`tddy-github`, `tddy-session-actions` and `tddy-workflow-recipes` wiring tests call them.

In `packages/tddy-session-store/api/session_actions.rs`:

```rust
/// The session actions reached from a session directory alone, when there is no host to relay to.
pub trait SessionDirActions: Send + Sync {
    fn list_actions_in_session_dir(&self, session_dir: &Path, query: &DiscoveryQuery) -> Result<ListActionsResponse, SessionActionsError>;
    fn invoke_action_in_session_dir(&self, session_dir: &Path, action_id: &str, data_json: &str) -> Result<serde_json::Value, SessionActionsError>;
    /// Parse, bound and check an authored manifest before a host round trip is spent on it.
    fn prevalidate_manifest_yaml(&self, yaml: &str) -> Result<ActionManifest, String>;
}
```

`ListActionsResponse` (fields `actions: Vec<ActionSummary>`, `total: usize`, `offset: usize`, `limit: Option<usize>`) moves beside it. `FsSessionActionEngine` implements the trait
over the existing functions of `session_dir.rs` and `authoring.rs`.

### 2. `tddy-agent-backend/session-pointer`, a library part

`packages/tddy-agent-backend/src/session_pointer.rs` (about 290 lines, no unit tests inside) moves whole to `packages/tddy-agent-backend/session-pointer/src/lib.rs`, crate
`tddy_agent_backend_session_pointer`. Dependencies: `tddy-fs/contract`, `serde`, `serde_json`, `libc`. `tddy-agent-backend/src/lib.rs` replaces `pub mod session_pointer;` by
`pub use tddy_agent_backend_session_pointer as session_pointer;`, the form `spawn_env` and the hooks already have, so the 40 or so other callers keep their path.
`tests/session_pointer.rs` stays. Registration: root `Cargo.toml` members, root `BUILD.bazel` (the two lists that name `spawn-env`), `tools/flat-dependencies/crates.json`
(class `library`), `Cargo.lock`.

### 3. How `tddy-tools` is given them

New `packages/tddy-tools/src/host_ports.rs`:

```rust
/// What this process reaches its host and its session directory through.
pub struct HostPorts {
    pub toolcall: Arc<dyn ToolcallClient>,
    pub session_actions: Arc<dyn SessionDirActions>,
}
pub struct HostPortsAlreadyInstalled;
pub fn install_host_ports(ports: HostPorts) -> Result<(), HostPortsAlreadyInstalled>;
pub(crate) fn host_ports() -> Result<&'static HostPorts, String>;
```

`host_ports()` without an installation is the error `no host ports are installed: the program must call install_host_ports`, returned to the caller as its own error. Nothing stands in.
`tddy-tools-cli/src/main.rs` installs them in `run`, beside the framing, with `.expect`, as it does the facilitating daemon.

`run_list_models` and `list_agent_models` take the adapters as a parameter, `adapters: &dyn LaunchAdapterRegistry`, after `catalog`; `main.rs:406` passes `&LaunchAdapters::builtin()`.

`github_token_for_session()` and `github_token_for_agent()` lose their `fs` parameter (`server.rs` 713, 760, 851): the client holds it. The thread with a runtime of its own stays.
`github_token_from` and `github_api_for`, test-only, go with the tests that used them.

### 4. Hand moves

Under 15 files.

| From | To | Notes |
|---|---|---|
| `tddy-agent-backend/src/session_pointer.rs` | `tddy-agent-backend/session-pointer/src/lib.rs` | § 2 |
| `tddy-toolcall/src/toolcall/client_wire.rs`, the 10 structs | `tddy-toolcall/api/client_wire.rs` | `toolcall/mod.rs` names them from `crate::api`, as it does `SshKeyRequest`. The unit test reads `AskRequestWire`, so it stays, in `toolcall/mod.rs`. `tddy-core/tests/core_foundations_shape.rs:99` reads the old file: re-point it |
| `tddy-toolcall/src/toolcall/restructure.rs`, `restructure_tools_enabled` | `tddy-toolcall/api/restructure.rs` | sole caller `tddy-tools` |
| `tddy-session-actions/src/session_actions/tool_gate.rs` (3 tests) | `tddy-session-store/api/session_action_gate.rs` | `session_actions/mod.rs` names both items from the interface; `tddy-sandbox-app/src/spawn.rs` and `mcp_tool_advertisement_audit.rs` keep their path. The api's unit target needs `serial_test` |
| `tddy-session-actions/src/session_actions/authoring.rs`: `author_prompt`, `extract_manifest_yaml`, `MAX_AUTHOR_ATTEMPTS` (4 tests) | `tddy-tools/src/action_authoring.rs` | `prevalidate_manifest_yaml`, `MAX_MANIFEST_BYTES` and 6 tests stay |
| `tddy-agent-backend/src/backend/model_catalog.rs` (1 test) | `tddy-tools/src/list_models/models_json.rs` | sole caller |
| `tddy-changeset/src/session_context.rs` | `tddy-tools/src/session_context.rs` | sole caller; `Session` is `tddy-graph`, a contract |

Tests that move with them: `extract_returns_a_bare_yaml_answer_trimmed`, `extract_unwraps_a_fenced_yaml_block`, `extract_unwraps_a_bare_fenced_block`,
`the_author_prompt_carries_a_suggested_id`; `a_host_that_has_not_claimed_the_action_surface_does_not_get_it`, `a_blank_claim_is_no_claim`,
`a_host_that_claims_the_action_surface_gets_it`; `renders_backend_models_as_the_daemon_tools_json_contract`.

### 5. Suites that move

| From | To | Tests |
|---|---|---|
| `tddy-changeset/tests/session_context_red_unit.rs` | `tddy-tools/tests/` | 1; `apply_session_context_merge_on` is reached as `tddy_tools::session_context` |
| `tddy-tools/tests/session_action_pipeline_integration.rs` | `tddy-session-actions/tests/` | 4; `tddy_core::` becomes `tddy_session_actions::` |
| `tddy-tools/tests/list_models_catalog.rs` | `tddy-tools/whole/tests/` | 5; each call gains `&LaunchAdapters::builtin()` |
| `tddy-tools/src/github_credential.rs`, its 6 unit tests | `tddy-tools/whole/tests/github_credential_acceptance.rs` | same names, `#[serial]`; they install the real ports and name the socket in `TDDY_SOCKET`. `github_token_for_session` becomes `pub` |
| `tddy-tools/src/server.rs`, `github_create_pull_request_returns_the_session_hosts_refusal_to_the_agent` and `serve_github_refusal` | the same new suite | 1; the tool is called with `call_tool_by_name` |

`a_refusal_stops_the_github_client_from_being_built` and `a_host_that_resolves_a_token_yields_a_client` tested the test-only `github_api_for`: in the new suite they map the result of
`github_token_for_session()` themselves, with the same assertions. In `tests/`, `git_ssh_unit.rs` and `session_source_unit.rs` change a `use` line only. In `tddy-tools-cli`, tests change nothing.

No test is lost or renamed.

### Documents

`packages/tddy-tools/README.md`, `docs/dev/guides/flat-dependencies.md` if it names the edge, and the crate README of `tddy-agent-backend` for the new part.

## Gates for the builder

Build the test targets of `tddy-tools` (and `whole`), `tddy-tools-cli`, `tddy-toolcall`, `tddy-session-actions` (and `whole/wiring-tests`), `tddy-session-store`, `tddy-agent-backend`,
`tddy-changeset`, `tddy-core`, `tddy-agent-launch`, `tddy-sandbox-app`. Run those of every crate edited, with `//tools/flat-dependencies:all`, and `scripts/run-ci-script-checks.sh` (the root manifests change).

## Decisions

- **Two PRs for the three rows, not one.** P374 and P380 are one change: the roster's facilitating daemon is the session tool client, and both edit the worktree ports, `action_tools.rs`,
  `mcp_primitives.rs` and the conversation tools. P373 is another: of `server.rs` it touches three production lines. One PR would be about 90 files, over what a review or a fixer can hold, and would
  save one rebase of a dozen shared lines and one CI run. Alternative, one PR, rejected for its size.
- **Ports are installed once, not passed.** About 20 free functions and CLI commands reach the relay; `install_facilitating_daemon` and the framing already work this way. Alternative, a parameter
  through every command and `PermissionServer::new`, rejected: it edits about 60 test calls and brings no isolation the process has use for. The adapters of `list-models` have one caller, so they are a parameter.
- **`SessionDirActions` is a new trait** rather than methods on `SessionActionEngine`: that port takes a repository and a data directory the daemon knows, and its fakes need not answer for a directory alone.
- **The session pointer is a library part**, not an interface: it is a file format and its reader over the `Fs` contract. The alias in `tddy-agent-backend` replaces a module at the same path; nothing new is re-exported.
- **Hand moves (operator, engine under investigation):** the seven of § 4 and the five of § 5.
- **Self-review of the contract against this document:** one row, one edge in the guard's output, and every `tddy_core` name in `tddy-tools/src` and `tddy-tools/tests` has a row in the table above.
  No part is a cascade: nothing needs an edge that is not allowed today, so no follow-up node is cut. Remove from `tddy-changeset`, `tddy-toolcall` and `tddy-agent-backend` any dependency the moves leave unused.
- **Found while building:** `cli::run_list_actions`, `cli::run_invoke_action`, their relay legs and `session_actions_cli` lose their `fs` parameter too (the engine behind the port holds it), so
  `tddy-tools-cli/src/main.rs` changes those two calls. All three unit tests of `client_wire.rs` stay in `toolcall/mod.rs` (module `client_wire_tests`), not the one the table names. Removed as unused:
  `anyhow` of `tddy-changeset`, `serial_test` of `tddy-session-actions` (now a dev-dependency of `tddy-session-store`).
