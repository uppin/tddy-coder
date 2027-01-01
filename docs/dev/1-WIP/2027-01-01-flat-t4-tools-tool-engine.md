# flat-t4 n31b: tddy-tools is given the exec tools' definitions (#flat-t4 31b)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-tools` stops naming the implementation of `tddy-tool-engine`. It names the engine's interface, and its program hands it the
  definitions of the tools the daemon runs.
- `StartSession`'s arguments and schema move to the interface, because `spawn_conversation` takes exactly them.
- The tools, their names, their schemas, what `tools/list` offers and what a call answers stay as they are.

## Rows cut

| Row | From | To |
|---|---|---|
| P383 | `tddy-tools` | `tddy-tool-engine` |

## Where the tool definitions are after this cut

**They do not move.** Every `work_item_*`, `work_queue_*`, `work_group_*` and project-home definition stays in `packages/tddy-tool-engine/src/`,
in the file it is in now. What goes is the list `tddy-tools` kept of the builders to call.

To add a queue tool after this node:

1. Write `packages/tddy-tool-engine/src/work_<what>_tools.rs`: the name, the `..._TOOL_NAMES` array and the `..._tool_defs()` function.
2. Add the builder to `stack_tool_defs()` in `work_queue_tools/defs.rs` and the names to `is_stack_tool` in `work_queue_tools.rs`. A tool
   that runs git goes to `stack_git_tool_defs()` and `WORK_ITEM_GIT_TOOL_NAMES` in `work_item_git_tools.rs` instead.
3. Decide who is offered it, in `work_queue_access.rs` and `is_stack_read_tool`.
4. Add the name to the full list in `packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs`.

**No edit in `tddy-tools/src` is needed**: `agent_tool_defs()` (§ 2) calls those two functions, and the server registers, lists and forwards what
it is given. A tool of a new family, in neither function, is added to `agent_tool_defs()`, in the engine.

`#queue-truth` #1699 (`open-pr`), #1702 (`readiness-limits`), #1705 (`operator-decisions`) and #1707 (`session-reports`) plan an edit of
`exec_tool_admission.rs` to admit their tools. After this node that edit falls away, and their new engine files meet nothing this node changes.

## What was verified on `e65978582`

`tddy_tool_engine` is named in code in six files of `tddy-tools`:

| File | Uses | Treatment |
|---|---|---|
| `src/exec_tool_admission.rs` | `tool_catalog` | already in the interface: `tddy_tool_engine_api::api::catalog` |
| | `project_home_tool_defs`, `project_home_git_tool_defs`, `stack_tool_defs`, `stack_git_tool_defs`, `work_group_session_tool_defs`, `session_message_tool_defs`, `session_file_tool_defs`, `base_freshness_tool_defs`, `request_path_access_tool_def`, `orchestrator_lsp_tool_defs`, `lsp_root_tool_defs` | injected (§ 2) |
| | `is_orchestrator_lsp_tool` | `tddy_lsp_executor_api::api::lsp_tools::LSP_TOOL_NAMES`, the same five names |
| | `project_home_offered_catalog`, in its unit tests | those three tests go to `whole` (§ 4) |
| `src/server.rs` | `is_stack_tool`, `is_stack_git_tool`, `is_work_group_session_tool` | membership in the injected groups (§ 3) |
| | `StartSessionArgs`, `start_session_schema_without_choices` (the server and 2 unit tests), `tool_catalog` | the interface (§ 1) |
| `src/cli/spawn_conversation.rs` | `StartSessionArgs` | the interface (§ 1) |
| `tests/spawn_conversation_universal.rs` | `offered_start_fields`, `HostChoice`, `StartChoices` | the interface (§ 1); stays where it is |
| `tests/pr_stack_tool_dispatch_acceptance.rs` | eight `..._TOOL_NAMES` arrays | goes to `whole` (§ 4) |

`src/restructure_tools.rs` and `tests/relay_dispatch_acceptance.rs` name the engine in comments only. `tddy-tools/whole` does not name it.
`src/remote_cli.rs` has a `StartSessionArgs` of its own, which is unrelated.

## Boundaries

- Edges gained, all allowed: `tddy-tools` → `tddy-tool-engine/api`; `tddy-tool-engine/api` → `tddy-service-interface` (interface),
  `tddy-changeset/format` (library) and `tddy-workflow` (contract); `tddy-tools-cli` (wiring) → `tddy-tool-engine`, which its tests already
  use; `tddy-tools/whole` (tests only) → `tddy-tool-engine`; the three callers of `start_session_args` below → `tddy-tool-engine/api`.
- No new crate, part, external crate, allowlist row or re-export.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, `tddy-work-queue`, and every `work_*_tools.rs` of the engine.
- P373 and P380 (n69) and P374 (n61) stay: `tddy-tools` goes on naming `tddy-core`, `tddy-session-tool-client` and `tddy-discovery`.

### What this does for P151, P313 and P34

None of them is cut here.

| Row | Caller | Prepared | Still to do there |
|---|---|---|---|
| P34 | `tddy-agent-launch` | `StartSessionArgs`, `StartContext` | `StartLedger` (a port), `project_home_allowed_tools`, `SessionToolRole` |
| P313 | `tddy-session-lifecycle` | `HostChoice`, `AgentChoice`, `SessionTypeChoice`, `StartChoices` | `session_offered_catalog_for`, `caller_records`, `tool_call_log`, `is_stack_tool`, `EngineExecTools`, `EXEC_TOOL_SERVICE` |
| P151 | `tddy-daemon-rpc` | the `start_session_args` names, in 5 source files and 1 wiring test | every tool port, request type and name array: about 45 files. `delivery_route` is its own move (n85) |

`AgentToolDefs` prepares nothing for P151: the daemon decides per session what to offer, and serves the calls.

## Placement

**Streak:** `#flat-t4`, node 31b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/tools-tool-engine`

## Dependencies

None on an API: n31 (#1594) has landed. Shared files with the PRs in flight:

| PR | Shared files |
|---|---|
| #1670 (n67, in CI) | `Cargo.lock`; one dependency line each in `packages/tddy-daemon-rpc/BUILD.bazel`, `packages/tddy-session-lifecycle/BUILD.bazel` and `packages/tddy-daemon-rpc/whole/worktree-tests/BUILD.bazel`. No `.rs` file |
| #1694 (n68, being built) | `Cargo.lock`, and one dependency line in `packages/tddy-session-lifecycle/BUILD.bazel`. No `.rs` file |

n69 (P373, P380) edits `server.rs` and `exec_tool_admission.rs` too, so it comes after this node.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `tools/flat-dependencies/allowlist/P383.json` is deleted.
- [x] `//tools/flat-dependencies:all` with the row gone: `guard_test` fails on exactly this edge, `tddy-tools` → `tddy-tool-engine`, in the crate and its
  test targets (40 lines). `api_diamond_wiring_test`, `api_unit_tests_test` and `lines_test` pass.
- No stubs are pushed.

## Green wave

Can start now; nothing blocks it. Second after #1670 if possible, so that the `BUILD.bazel` lines are resolved once.

## Plan

### 1. `start_session_args` moves into `tddy-tool-engine/api`

The module and its child `schema` (329 and 376 lines) move whole. Signatures do not change:

```rust
pub const START_SESSION: &str;
pub struct StartSessionArgs { /* … */ }
pub struct HostDocumentAttachment { /* … */ }
pub const CONTEXT_FILLED_FIELDS: &[(&str, &str)];
pub const INTERNAL_START_FIELDS: &[(&str, &str)];
pub struct HostChoice { pub daemon_instance_id: String, pub label: String }
pub struct AgentChoice { /* … */ }
pub struct SessionTypeChoice { pub session_type: String, pub label: String }
pub struct StartChoices { /* … */ }
pub struct StartContext { /* … */ }
impl StartSessionArgs { pub fn into_request(self, context: StartContext) -> StartSessionRequest; }
pub fn start_session_schema(choices: &StartChoices) -> Value;
pub fn start_session_schema_without_choices() -> Value;
pub fn offered_start_fields(choices: &StartChoices) -> Vec<String>;
```

Callers, each re-pointed to `tddy_tool_engine_api::api::start_session_args`: `tddy-tools` (3 files); `tddy-agent-launch` (`conversation_spawn_handler.rs`);
`tddy-session-lifecycle` (`svc_list_exec_tools_wiring.rs`); `tddy-daemon-rpc` (`exec_tool/project_home/port.rs`, `exec_tool/project_home_start_options.rs`,
`exec_tool/work_item_git_tools/{item_git_legs.rs, group_legs/ports.rs, group_legs/spawn_leg.rs}`, and
`whole/worktree-tests/tests/work_group_session_acceptance.rs`); the engine's own modules and tests. Two comments in `tddy-toolcall/api` name the old path.

### 2. The definitions as a value

New `packages/tddy-tool-engine/api/agent_tools.rs`:

```rust
/// The definitions of the exec tools an agent's tool server registers beside the static catalog
/// ([`tool_catalog`](super::catalog::tool_catalog)). Registered so that a call dispatches; offered to a
/// session only when the daemon admits them for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentToolDefs {
    /// The work-queue tools: plan, read and git. `list-tools` lists them and `call-tool` forwards them.
    pub work_queue: Vec<ToolDef>,
    /// The tools of a work group's own session. `call-tool` forwards them.
    pub work_group_session: Vec<ToolDef>,
    /// Every other one: project home, messages, files, base freshness, path access and language servers.
    pub session: Vec<ToolDef>,
}
```

New `packages/tddy-tool-engine/src/agent_tool_defs.rs`, which takes over the list in `project_home_remote_tool_defs`:

```rust
/// Every definition an agent's tool server registers beside the static catalog.
pub fn agent_tool_defs() -> AgentToolDefs;
```

`work_queue` is `stack_tool_defs()` then `stack_git_tool_defs()`; `work_group_session` is `work_group_session_tool_defs()`; `session` is the other eight.

### 3. `tddy-tools` is given them

`exec_tool_admission.rs` holds them in a type that replaces `EXEC_CATALOG_NAMES`, `project_home_remote_tool_defs`, `stack_remote_tool_defs` and the free
function `is_advertised`:

```rust
/// The exec tools this server can forward: the static catalog and the definitions it was given.
#[derive(Debug)]
pub struct ExecCatalog { /* defs: AgentToolDefs, names: HashSet<String> */ }

impl ExecCatalog {
    pub fn new(defs: AgentToolDefs) -> Self;
    /// The given definitions, as MCP tool definitions.
    pub fn given_tool_defs(&self) -> Vec<RemoteToolDef>;
    /// The work-queue tools alone.
    pub fn work_queue_tool_defs(&self) -> Vec<RemoteToolDef>;
    /// Whether `call-tool` forwards `name` to the daemon: a work-queue or a group-session tool.
    pub fn is_forwarded_by_name(&self, name: &str) -> bool;
    pub fn is_advertised(&self, name: &str, admitted: &[String]) -> bool;
}
```

| Signature after | Callers |
|---|---|
| `PermissionServer::new(fs: Arc<dyn Fs>, tools: AgentToolDefs) -> Self` | `tddy-tools-cli/src/main.rs`, `cli/session_tools.rs`, 20 unit tests, 18 calls in 8 test files |
| `PermissionServer::advertised_tool_defs(fs: &Arc<dyn Fs>, tools: AgentToolDefs) -> Vec<RemoteToolDef>` | `cli/session_tools.rs`, 2 test files |
| `run_list_tools(fs: &Arc<dyn Fs>, tools: AgentToolDefs, args: ListToolsArgs) -> Result<()>` | `tddy-tools-cli/src/main.rs` |
| `run_call_tool(fs: &Arc<dyn Fs>, tools: AgentToolDefs, args: CallToolArgs) -> Result<()>` | `tddy-tools-cli/src/main.rs` |

`PermissionServer` keeps an `Arc<ExecCatalog>`. The three guarded arms of `call_tool_by_name` become one. `tddy-tools-cli` passes
`tddy_tool_engine::agent_tool_defs::agent_tool_defs()` in all three places.

A test that is not about the given tools passes `AgentToolDefs::default()`. The unit test `call_tool_by_name_dispatches_mcp_tool_and_rejects_unknown`
passes one `work_queue_status` definition; its assertions stay.

### 4. Suites

| Suite | Tests | Goes to |
|---|---|---|
| `tddy-tools/tests/pr_stack_tool_dispatch_acceptance.rs` | 3 | `tddy-tools/whole/tests/`, by the engine |
| `exec_tool_admission.rs`, inline: `a_project_home_session_is_advertised_its_read_only_tools_and_the_project_home_tools`, `an_ordinary_session_is_advertised_the_exec_catalog_without_the_project_home_tools`, `an_admitted_answer_is_advertised_exactly_as_the_daemon_gave_it` | 3 | new `tddy-tools/whole/tests/exec_tool_admission_acceptance.rs`, by hand |
| the other inline tests of that module | 3 | stay |

New, in `tddy-tool-engine/tests/agent_tool_defs.rs`:

- `every_tool_a_project_home_session_is_offered_can_be_registered`: each name of `project_home_offered_catalog()` is in the static catalog or in `agent_tool_defs()`.
- `the_work_queue_group_holds_exactly_the_tools_the_queue_predicates_name`: `is_stack_tool` or `is_stack_git_tool` is true for each name of the group and for no other given tool.
- `no_tool_is_given_twice`.

The first is why a later tool cannot be offered by the daemon and be unknown to the agent's server.

### 5. Manifests

- `tddy-tools/BUILD.bazel`: `//packages/tddy-tool-engine` becomes `//packages/tddy-tool-engine/api:api`. `Cargo.toml` keeps its line, as
  `tddy-session-activity` does: the interface has its Bazel form alone.
- `tddy-tools-cli`: the engine goes from the test dependencies to `deps`, in both manifests.
- `tddy-tools/whole`: gains `tddy-tool-engine`, `rmcp` and `serial_test` for tests; the macro finds the new suites. `Cargo.lock` by `//:crates_repin`.
- `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc` and its `whole/worktree-tests`: gain `//packages/tddy-tool-engine/api:api`.
- Docs at wrap: `tddy-tools/README.md` (§ Architecture), the engine's docs, and the move of the code-issue record `complexity-start-session-args-schema-schema-offering.md`'s
  location. `docs/dev/todo/2026-12-30-tddy-tools-reads-the-tool-catalogue-from-the-engine.md` is closed by this node.

### Moves (`plan.jsonl`)

Kept at `/home/coder/flat-t4-notes/n31b/plan.jsonl`; take a new `snapshot` before use.

```jsonl
{"op":"move_module_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-tool-engine/src/start_session_args.rs","path":"start_session_args"},"to":"packages/tddy-tool-engine/api","reexport":"none"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-tools/tests/pr_stack_tool_dispatch_acceptance.rs","path":"pr_stack_tool_dispatch_acceptance"},"to":"packages/tddy-tools/whole"}
```

`restructure check --deep` on `e65978582`, with an engine built from `c0f4ea285` (#1693): **no findings** for both lines. It lists the two files that
move and every caller above. The plan was not applied, so what the build finds after it is still open.

By hand: the three inline tests. The engine has no operation that takes a test function out of an inline module into a test binary of another crate
(`docs/dev/todo/2027-01-01-restructure-move-item-does-not-cross-crates.md`, in #1670). Compare test names before and after.

Order: move 1, build; § 2; § 3 with its callers; move 2 and the hand move; § 5; the guard.

### Gates

`//tools/flat-dependencies:all`, and the tests of `tddy-tool-engine` (its api too), `tddy-tools`, `tddy-tools/whole` and `tddy-tools-cli`; then, as
their code or manifests change, `tddy-agent-launch`, `tddy-daemon-rpc` with `whole/worktree-tests`, and `tddy-session-lifecycle`, in batches.

## Decisions

- **The definitions are injected, not moved.** The record of #1594 proposed a part that holds them. That takes the definitions, names and schemas
  out of about 30 engine modules, where each sits beside the port and the handler of its tool; it rewrites the files `#queue-truth` is about
  to edit, and a library part could not hold `StartSession`'s, whose types come from `tddy-service-interface`. Injection leaves them in place,
  and a new tool rebuilds the engine and the programs, not `tddy-tools`. The engine's size is a separate matter.
- **`start_session_args` goes to the interface and is not injected.** `SpawnConversationInput` is deserialized into that type, and `schemars` asks for its
  schema without an instance. #1594 held that a generated schema is not api material; this one is the description of an api type, computed from its own
  values, as `tool_catalog` is. A library part may not depend on `tddy-service-interface`.
- **A plain value, not a trait.** The definitions are constant for a build; there is nothing to call later.
- **`AgentToolDefs` has a `Default`**, the server that is given no tools, for tests. The parameter is required, so a program that forgets it does not
  compile, and the suites of `tddy-tools-cli` and `whole` read the real list.
- **The three name checks become membership.** Each predicate is true for exactly the names of its definitions today (read on this commit), and the
  second new engine test holds that.
- **Contract self-review:** the row that is deleted is the only one of `tddy-tools` this plan covers, every use in the table above has a treatment, and no
  other row is made or removed.

## Risks

- **`tools/list` loses a tool.** `exec_tool_admission_acceptance` pins the whole list for a project-home session, and `every_tool_a_project_home_session_is_offered_can_be_registered` covers later ones.
- **The move re-points callers in three wiring-heavy crates.** The lines are `use` lines and paths, but the builds are the largest of the workspace.
- **`api` gains three dependencies**, so what depends on it rebuilds when `tddy-service-interface` changes. All six (`tddy-coder`, `tddy-daemon-sandbox`,
  `tddy-model-registry`, `tddy-sandbox-runner`, `tddy-session-activity` and its api) already name that crate.
- **Order with `#queue-truth`:** a node that lands first and edits `exec_tool_admission.rs` conflicts with § 3. The resolution is to drop that edit.
