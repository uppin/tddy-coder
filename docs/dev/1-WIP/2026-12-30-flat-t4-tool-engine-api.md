# flat-t4 TE: an api for tddy-tool-engine, and four callers on it (#flat-t4 31)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- New `packages/tddy-tool-engine/api` (`tddy_tool_engine_api`): the tool outcome, the static exec catalog, the exec-tool service's names, the follow page and its cursor, three watch and inbox limits, and a port that runs one exec tool.
- `tddy-tool-engine` implements the port over `execute_tool_with_env`. Wiring injects it.
- `tddy-daemon-sandbox`, `tddy-model-registry`, `tddy-sandbox-runner` and `tddy-session-activity` name the api only.

## Rows cut

P164 `tddy-daemon-sandbox` -> `tddy-tool-engine`, P213 `tddy-model-registry` -> `tddy-tool-engine`, P233 `tddy-sandbox-runner` -> `tddy-tool-engine`, P255 `tddy-session-activity` -> `tddy-tool-engine`.

**Left out:** P383 `tddy-tools` -> `tddy-tool-engine`; its row file stays byte-identical (see Decisions).

## Boundaries

- Classes: `tddy-tool-engine` and the four callers are deep modules. An `:api` needs no row in `crates.json`. `tddy-sandbox-runner/whole`, `tddy-daemon` and `tddy-daemon-sandbox/whole/wiring-tests` are wiring.
- New edges: `tddy-tool-engine/api` -> `tddy-fs/contract`, `tddy-task/api`; the four callers -> `tddy-tool-engine/api`; `tddy-sandbox-runner/whole` and `tddy-daemon-sandbox/whole/wiring-tests` -> `tddy-tool-engine` (wiring).
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No external crate is added.
- Size (`lines.py`, production): `tddy-tool-engine` 11,869 and `tddy-session-activity` 11,215, both over the limit; about 200 lines leave the engine for the api, and session-activity gets path changes only. `tddy-daemon-sandbox` 4,878, `tddy-model-registry` 2,490, `tddy-sandbox-runner` 2,691. Treatment: none here; the two splits are separate planned work.
- Out of scope: P34, P151 and P313, the hub callers (n75, n85, n79).

## Placement

**Streak:** `#flat-t4` — node 31
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/tool-engine-api`
**Why standalone:** it needs no other node.

## Dependencies

No behaviour need on an open node. Shared files with open PRs:

| Node | Shared files | Order |
|---|---|---|
| #1593 (n28) | `tddy-daemon-sandbox` (`jail_host_bridge.rs`, `sandbox_session.rs`, `BUILD.bazel`) for P156; `tddy-session-activity` manifests for P248 | The one real overlap: both add or retype fields of `DaemonToolHandler` and its test fixture. **This node lands second** and adds its field to what is there |
| #1592 (n27) | `tddy-daemon-sandbox/BUILD.bazel` and its `whole/wiring-tests/BUILD.bazel` | whoever lands second rebases |
| #1590 | `tddy-daemon-sandbox` (P155) and `tddy-sandbox-runner` (P230), per its plan | whoever lands second rebases; imports only |
| #1582 | `tddy-session-activity/BUILD.bazel`; root `BUILD.bazel`, `Cargo.lock` | neighbouring lines |
| #1583, #1588, #1589 | root `BUILD.bazel`, `Cargo.lock` | neighbouring lines |
| n58 | `tddy-tool-engine/src/lib.rs`, `session_follow.rs`, `BUILD.bazel` | n58 lands second; its edits there are paths only |

Needed by: n75 (P34), n79 (P313), n85 (P151).

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the four row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n75, n79, n85

## Plan

### 1. `tddy-tool-engine/api`

`BUILD.bazel`: `tddy_rust_api(crate_name = "tddy_tool_engine", crates = ["serde", "serde_json"], proc_macro_crates = ["async-trait"], deps = [tddy-fs/contract, tddy-task/api])`. `has_api = True` on the crate; `"tddy-tool-engine/api"` in the root `BUILD.bazel` package list.

| Module | Items, signatures as they are today | From |
|---|---|---|
| `outcome` | `pub struct ToolOutcome { pub result_json: String, pub is_error: bool, pub error_message: String, pub job_id: String, pub job_running: bool }`; `ok(result_json: impl Into<String>) -> Self`, `err(msg: impl Into<String>) -> Self`, `err_json(result: serde_json::Value) -> Self` | `src/lib.rs`. The three constructors go from `pub(crate)` to `pub`: a crate cannot add methods to another crate's type |
| `catalog` | `pub struct ToolDef { pub name: String, pub description: String, pub input_schema_json: String }`, `pub fn tool_catalog() -> Vec<ToolDef>`, and the unit test | `src/catalog.rs`, whole |
| `exec_tool` | `pub const EXEC_TOOL_SERVICE: &str`, `pub const IN_JAIL_RELAYABLE_EXEC_TOOLS: [(&str, &str); 2]` | `src/exec_tool_entry.rs`; `build_exec_tool_entry` stays |
| `follow` | `pub struct FollowPage<T> { pub items: Vec<T>, pub next_cursor: String, pub has_more: bool, pub clamped_to: Option<usize> }`, `pub const FOLLOW_PAGE_DEFAULT: usize`, `pub const FOLLOW_PAGE_MAX: usize`, `pub fn page_size(limit: Option<usize>) -> (usize, Option<usize>)`, `pub fn parse_cursor(cursor: &str) -> Result<Option<u64>, String>` | `src/session_follow.rs`. `ActivityPage`, `page_activity` and `page_transcript` stay |
| `watch` | `pub const WATCH_KINDS: [&str; 15]`, `pub const MAX_EVENTS_PER_WAIT: usize` | `src/project_home_watch_tools.rs`, `src/project_home_watch_stream_tools.rs` |
| `inbox` | `pub const MAX_WAIT_MS: u64` (20,000; not the one in `task_tools`) | `src/project_home_inbox_tools.rs` |
| `exec_tools` | the port below | new |

```rust
/// One exec-tool call. A struct: `execute_tool_with_env` has seven parameters, and `&self` would make eight.
pub struct ExecToolCall<'a> {
    pub fs: &'a dyn tddy_fs_contract::Fs,
    pub worktree_root: &'a Path,
    pub tool_name: &'a str,
    pub args_json: &'a str,
    pub tasks: &'a dyn Tasks,
    pub session_id: &'a str,
    /// Laid over the environment of the commands the tool spawns.
    pub extra_env: &'a [(String, String)],
}

#[async_trait]
pub trait ExecTools: Send + Sync {
    async fn execute(&self, call: ExecToolCall<'_>) -> ToolOutcome;
}
```

It mirrors `pub async fn execute_tool_with_env(fs: &dyn Fs, worktree_root: &Path, tool_name: &str, args_json: &str, tasks: &dyn Tasks, session_id: &str, extra_env: &[(String, String)]) -> ToolOutcome`.

The engine re-exports its api and keeps each moved name at its module path, so the callers whose rows stay are not edited. New `src/engine_exec_tools.rs`: `pub struct EngineExecTools;`, which implements `ExecTools` by calling `execute_tool_with_env`; its test runs a `Read` and a `Shell` with an `extra_env` variable through the port.

### 2. Every use the four callers make

**P255 `tddy-session-activity`** (values only)

| Use | Goes to |
|---|---|
| `src/project_notification_log.rs:51` `MAX_WAIT_MS` | `api::inbox` |
| `src/project_notification_log.rs:52` `page_size`, `parse_cursor` | `api::follow` |
| `src/project_notification_log/{paging,record}.rs` `FollowPage` | `api::follow` |
| `src/session_watches.rs:46` `MAX_EVENTS_PER_WAIT` | `api::watch` |
| `tests/session_watches_unit.rs:278` `WATCH_KINDS` | `api::watch` |

**P233 `tddy-sandbox-runner`**

| Use | Goes to |
|---|---|
| `src/conversation_root.rs:49`, `src/runner.rs:82`, `:3215` `IN_JAIL_RELAYABLE_EXEC_TOOLS` | `api::exec_tool` |
| `src/runner.rs:117` `EXEC_TOOL_SERVICE` | `api::exec_tool` |
| `src/runner.rs:1864` `execute_tool_with_env` | `ExecTools::execute` on a new field `tools: Arc<dyn ExecTools>` of `InJailToolExecutor` |

Injection: `run_workspace_tool_runner(args, worktree, fs, tasks, tools: Arc<dyn ExecTools>)` and its `_inner`. The only caller is `whole/src/main.rs:48`, which passes `EngineExecTools`. `run_sandbox_runner` and `run_exec_plan` run no tool and do not change.

**P213 `tddy-model-registry`**

| Use | Goes to |
|---|---|
| `src/tool_dispatcher.rs:39`, `src/service.rs:332`, `tests/model_registry_store_unit.rs:1062` `tool_catalog` | `api::catalog` |
| `src/tool_dispatcher.rs:77` `execute_tool` (which passes an empty `extra_env`) | `ExecTools::execute` with `extra_env: &[]`, on a new field of `EngineToolDispatcher` |

Injection: `tools: Arc<dyn ExecTools>` as the last parameter of `build_model_acp_entry` (six), `ModelAcpService::new` (six) and `EngineToolDispatcher::new` (six), and a field of `StreamContext`. Production caller: `tddy-daemon/src/runtime/mount_entries.rs:172`. Tests: `src/lib.rs:161`, `tests/model_acp_service_acceptance.rs:278` and `:903`.

**P164 `tddy-daemon-sandbox`**

| Use | Goes to |
|---|---|
| `src/conversation_tool.rs` `ToolOutcome` | `api::outcome` |
| `src/conversation_tool.rs` `execute_tool_with_env`, two calls | `ExecTools::execute`, on a new field `tools: &'a dyn ExecTools` of `ToolCall` and `Arc<dyn ExecTools>` of `DaemonToolHandler` |
| `tests/tool_catalog_sync.rs:17` `tool_catalog` | `api::catalog` |

Injection: a process slot `src/exec_tools_slot.rs`, the twin of `host_relay_slot.rs`: `install_exec_tools(Arc<dyn ExecTools>) -> Result<(), ExecToolsAlreadyInstalled>` and `exec_tools() -> Result<Arc<dyn ExecTools>, NoExecTools>`. `dial_and_bridge_with_egress` reads it where it reads `host_relay()`, so a process that skipped it fails at the dial with the named error. Installers, each beside its `install_host_relay`:

- `tddy-daemon/src/runtime/build_context.rs:153`
- `tddy-session-lifecycle/src/connection_service/svc_host_builders/stores.rs:11` (its jail suites reach a jail through this default)
- the suites that call `dial_and_bridge` themselves: `tddy-daemon-sandbox/whole/wiring-tests/tests/{dial_and_bridge,sandbox_session_stdio}_acceptance.rs` and `tddy-daemon-rpc/whole/wiring-tests/tests/in_jail_conversation_acceptance.rs`

### 3. Tests that ran the real engine

No suite moves. Two places need a double of `ExecTools`, written in the test file, that answers `Read` and `Write` through `call.fs` under `call.worktree_root`:

- `tddy-daemon-sandbox/src/sandbox_session.rs`, fixture `a_tool_handler` (three tests).
- `tddy-model-registry/tests/model_acp_service_acceptance.rs`: `an_assistants_assigned_tools_run_against_the_sessions_workspace` and `a_tool_calls_result_reaches_the_client_and_not_just_the_model`. Its other tests never reach a tool.

### 4. Gates

Guard; `-Dwarnings` builds and tests of `tddy-tool-engine` and its api, `tddy-daemon-sandbox`, `tddy-model-registry`, `tddy-sandbox-runner` and its `whole`, `tddy-session-activity`; builds of `tddy-session-lifecycle`, `tddy-daemon` and the two wiring-test packages. The seatbelt suites run on macOS only, so here they are built, not run.

## Decisions

- **P383 is left out: it is its own cascade.** `tddy-tools` uses eleven definition builders from ten modules (`project_home_tool_defs`, `stack_tool_defs`, `stack_git_tool_defs`, ...), four name checks, and `StartSessionArgs` with its schema. `project_home_tool_defs` alone gathers definitions and names from over twenty engine modules, so cutting the row moves the whole tool catalogue. That is generated schema, not api material. Follow-up node: **n31b tool-catalogue**, a part of `tddy-tool-engine` that holds the definitions, their names and the `StartSession` arguments; it also shrinks an engine that is over the size limit. No node needs P383 before then.
- **`tool_catalog`, `page_size` and `parse_cursor` go into the api although they are functions.** They read nothing, keep nothing and choose nothing: ten constant definitions, and the encoding of the cursor and limit in the `FollowPage` contract.
- **The port is `ExecTools`, not the node map's `ToolExecutor`.** `tddy-agent-backend` already has a `ToolExecutor`, which `tddy-core` re-exports.
- **A process slot in `tddy-daemon-sandbox`, not a parameter.** `dial_and_bridge` has 13 parameters and `dial_and_bridge_with_egress` 14, called from `tddy-agent-launch` and three suites; the host relay, the framing and the backend already arrive by slot at the same call.
- **`tddy-session-lifecycle` names `EngineExecTools` in its default.** It adds no edge, since P313 stands and it installs `RunnerHostRelay` on the same lines. n79 moves both to `tddy-daemon`.
- **The engine re-exports its own api**, as the guide asks of an implementation. No other crate re-exports it.
- **Contract self-review:** the four deleted files are the four rows of `Rows cut`, and P383's is untouched. The use tables come from a grep of `tddy_tool_engine` over each caller's `src`, `tests` and parts; every hit that is not a comment is in one. The guard result is in the PR.

## Risks

- A process that bridges a jail without going through the daemon's or the session host's setup gets `NoExecTools` at the dial. The three suites above are the only such callers today.
- `ExecTools::execute` must stay `Send`: the runner awaits it in `tokio::spawn`.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [x] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
