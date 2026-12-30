# flat-t4 TP: tddy-github and tddy-tool-engine off the tddy-core facade (#flat-t4 58)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-toolcall/api` gains the two executor ports the tool engine calls, `LspExecutor` and `RestructureExecutor`, with their query value, tool names and process slots.
- The session display-name rule moves to the `tddy-changeset/format` library, and `contain_remote_path` moves into `tddy-tool-engine`, its only caller.
- `tddy-tool-engine` and `tddy-github` name the owners' apis and libraries. `tddy-github` no longer knows the session's toolcall socket.

## Rows cut

P177 `tddy-github` -> `tddy-core`, P365 `tddy-tool-engine` -> `tddy-core`.

**Left out:** none.

## Boundaries

- Classes: `tddy-github`, `tddy-tool-engine`, `tddy-toolcall`, `tddy-changeset`, `tddy-git`, `tddy-agent-launch` and `tddy-core` are deep modules; `tddy-changeset/format` and `tddy-ssh-key/login-run` are libraries; `tddy-github/whole/wiring-tests` is `wiring_tests_only`. No class changes and no new package.
- New edges: `tddy-tool-engine` -> `tddy-toolcall/api`, `tddy-changeset/api`, `tddy-changeset/format` (today a dev edge), `tddy-ssh-key/login-run`; `tddy-github` -> `tddy-session-store/api`; `tddy-agent-launch` -> `tddy-changeset/format` (today a dev edge); `tddy-github/whole/wiring-tests` -> `tddy-toolcall`, `tddy-stdio-testing`.
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No external crate is added; `serial_test` is already in the workspace.
- Size (`lines.py`, production): `tddy-tool-engine` 11,869, over the limit, grows by about 25 lines (`contain_remote_path`). `tddy-github` 2,330, `tddy-toolcall` 1,310, `tddy-changeset` 2,164 and its format 2,172, `tddy-git` 2,160. Treatment: none here; the engine's split is separate planned work, and n31 takes about 200 lines out of it.
- Out of scope: the other callers of the executor slots (`tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-lsp-executor`, `tddy-sandbox-app`, `tddy-daemon`), which keep their paths, and `tddy-tools` (n69).

## Placement

**Streak:** `#flat-t4` — node 58
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/toolcall-ports`
**Why standalone:** it needs no other node.

## Dependencies

No behaviour need on an open node. Shared files with open PRs:

| Node | Shared files | Order |
|---|---|---|
| #1594 (n31) | `tddy-tool-engine/src/lib.rs`, `src/session_follow.rs`, `BUILD.bazel` | **This node lands second**: its edits there are import paths only |
| #1587 | `tddy-agent-launch/src/start_request_checks.rs`, `BUILD.bazel`, `Cargo.toml` | #1587 is ready, so this node lands second; one call and one manifest line |
| #1582 | `tddy-agent-launch/BUILD.bazel`; other files of `tddy-git` | whoever lands second rebases |
| #1590 | P206 `tddy-lsp-executor` -> `tddy-core`, per its plan | No shared file. `LspExecutor` and `RestructureExecutor` have no api on master, so #1590 can only cut P206 after this node lands |

Needed by: n69 (`tddy-tools`), n76 (P10), n84 (P128).

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the two row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n69, n76, n84

## Plan

### 1. `tddy-toolcall/api`: `lsp` and `restructure`

Moved from `src/toolcall/{lsp,restructure}.rs`, signatures unchanged. The source files become `pub use crate::api::lsp::*;` and `pub use crate::api::restructure::*;`, which is what `src/toolcall/transition.rs` already is.

```rust
// api/lsp.rs, with its unit test
#[derive(Debug, Clone)]
pub struct LspQuery { pub target: String, pub file: String, pub line: u32, pub character: u32, pub symbol_query: Option<String> }
pub trait LspExecutor: Send + Sync {
    fn is_available(&self, repo_dir: &Path) -> bool;
    fn diagnostics(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;
    fn definition(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;
    fn references(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;
    fn hover(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;
    fn symbols(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;
    fn workspace_diagnostics(&self, repo_dir: &Path) -> Result<serde_json::Value, String>;
}
pub fn register_lsp_executor(executor: Arc<dyn LspExecutor>);
pub fn lsp_executor() -> Option<Arc<dyn LspExecutor>>;

// api/restructure.rs
pub const RESTRUCTURE_TOOL_NAMES: [&str; 6];
pub fn is_restructure_tool(tool_name: &str) -> bool;
#[async_trait::async_trait]
pub trait RestructureExecutor: Send + Sync {
    async fn execute(&self, worktree: &Path, tool_name: &str, args: &serde_json::Value) -> Result<serde_json::Value, String>;
}
pub fn register_restructure_executor(executor: Arc<dyn RestructureExecutor>);
pub fn restructure_executor() -> Option<Arc<dyn RestructureExecutor>>;
```

`RESTRUCTURE_TOOLS_ENV` and `restructure_tools_enabled` stay in `src/toolcall/restructure.rs`, because the second reads the environment. The api's `BUILD.bazel` already has `serde_json` and `async-trait`.

The registrations do not change: `tddy-daemon/src/runtime/mount_host.rs:574` and `:580`, and `tddy_lsp_executor::register`, called by `tddy-sandbox-app/src/main.rs:639`.

### 2. `tddy-changeset/format`: `session_display_name`

Moves from `tddy-changeset/src/session_display_name.rs`: `pub const DISPLAY_NAME_MAX_CHARS: usize`, `pub enum DisplayNameError { TooLong { chars: usize, max: usize }, ControlCharacter }`, `pub fn normalize_display_name(raw: &str) -> Result<Option<String>, DisplayNameError>`. `rename_session` and `RenameSessionError` stay in `tddy-changeset` and import them.

- `tddy-agent-launch/src/start_request_checks.rs:281` names `tddy_changeset_format::session_display_name::normalize_display_name`. Its other uses of the module are `rename_session` and do not change; the same holds for `tddy-daemon-rpc` and `tddy-session-activity`.
- `tddy-changeset/tests/session_display_name.rs`: the five tests of the rule move to `tddy-changeset/format/tests/session_display_name.rs`; the five about renaming a record stay.

### 3. P365: every use `tddy-tool-engine` makes of `tddy-core`

| Use | Goes to |
|---|---|
| `src/lsp_tools.rs` `lsp_executor`, `LspQuery`; `tests/lsp_dispatch_test.rs` `register_lsp_executor`, `LspExecutor`, `LspQuery` | `tddy_toolcall_api::api::lsp` |
| `src/restructure_tools.rs` `restructure_executor`; `src/lib.rs:235`, `src/shell/remote_tools.rs:41` `is_restructure_tool` | `tddy_toolcall_api::api::restructure` |
| `src/shell.rs`, `src/shell/remote_tools.rs` `contain_remote_path(remote_root: &str, arg_path: &str) -> Result<String, String>` | new private module `src/shell/remote_path.rs`, moved from `tddy-git/src/ssh_exec.rs` |
| the same two files, `shell_single_quote` | `tddy_ssh_key_login_run::shell_single_quote`, the function `tddy-core` re-exports |
| `src/project_home_lifecycle_tools/rename_session.rs` `normalize_display_name` | `tddy_changeset_format::session_display_name` |
| `src/work_queue_tools/caller_records.rs:59` `read_session_metadata_on` | `tddy_changeset_api::api::session_metadata` |
| `caller_records.rs` `unified_session_dir_path`; `SessionWorkQueues`, `SessionWorkQueueError`, `NO_WORK_QUEUE_HINT`; `WorkQueueStore`, `WorkQueueStoreError` | `tddy_changeset_format::{session_lifecycle, session_work_queue, work_queue_store}` |
| `src/work_queue_tools.rs` `WorkQueueRecord` | `tddy_changeset_format::work_queue_store` |
| `src/project_home_git_tools.rs` `is_orchestrator_role`; `src/start_session_args/schema.rs` `ORCHESTRATOR_ROLE` | `tddy_changeset_format::session_metadata` |
| `src/project_home_lifecycle_tools.rs`, `tests/project_home_lifecycle_tools.rs` `OrchestrationMark`, `OrchestrationMarkKind` | `tddy_changeset_format::orchestration_mark` |
| `src/session_follow.rs` `SequencedActivity`, `PendingQuestion`; `tests/session_follow_paging.rs` `append_agent_activity_on`, `read_all_sequenced_agent_activity_on`, `AgentActivityRecord`, `SequencedActivity` | `tddy_changeset_format::{agent_activity, pending_question}` |
| `src/work_queue_access.rs`, `src/work_group_session_tools.rs`, `src/work_queue_tools/tests.rs`, `caller_records.rs` tests, `tests/work_queue_access.rs`, `tests/work_group_session_access.rs`: `WorkQueue`, `WorkItem`, `Changeset`, `AssignedPr`, `GithubPrStatus`, `GroupStack`, `WorkItemGroup` | `tddy_changeset_format::changeset` |

`tddy-core/src/lib.rs:28` drops `contain_remote_path` from its re-export; no other code names it, and `tddy-git`'s architecture doc loses the mention at wrap. The function has no test today, so `remote_path.rs` gets three: a relative path is joined to the root, `..` is refused, and a sibling that shares the root's prefix is refused.

### 4. P177: every use `tddy-github` makes of `tddy-core`

| Use | Goes to |
|---|---|
| `src/{github_rest_common,pr_api,stacks,user_api}.rs` `WorkflowError` | `tddy_session_store_api::api::error::WorkflowError`, the type `tddy-github/api` already names |
| `src/pr_api.rs` `request_github_token_from_session`, used only by `ask_the_session_host`, used only by `RealGithubPrApi::asking_the_session_host` | both functions are deleted: no production code calls the constructor |
| `tests/github_rest_call_carries_the_session_hosts_token.rs` `GithubCredentialHandler`, `ToolcallRpcService`, `install_stdio_framing` | the suite moves to `whole/wiring-tests/tests/` and names `tddy_toolcall::toolcall` |

`RealGithubPrApi::asking(fs, repo, ask: impl Fn() -> Result<String, String> + Send + Sync + 'static)` stays, and is the injection point. The moved suite passes it a closure that runs `request_github_token_from_session` on a thread and runtime of its own, as `ask_the_session_host` does today, so its four tests keep their assertions. `tddy-stdio-testing` and `serial_test` leave `tddy-github`'s manifest with it.

`tests/git_plumbing_shape.rs:201` explains in a comment why `tddy-core` may stay a dependency; the comment goes.

### 5. Gates

Guard; `-Dwarnings` builds and tests of `tddy-toolcall` and its api, `tddy-changeset` and its format, `tddy-git`, `tddy-github` and its wiring tests, `tddy-tool-engine`; builds of `tddy-core`, `tddy-lsp-executor` and `tddy-agent-launch`.

## Decisions

- **The executor slots move into the api with their traits, and are not replaced by a parameter** (the fork in the node map). `tddy-toolcall/api` already holds the `transition` slot and the submit-result slot, by #1543. A parameter on `execute_tool` would reach its callers in several packages and most of the engine's suites, and `tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-sandbox-app` read the same slots. A second slot inside the engine was rejected too: a host that filled one and not the other would report "no language server" while it has one.
- **An empty slot keeps today's answers**: "no language server available", "no warm index available", and the `ReadLints` note. This node changes no behaviour.
- **`contain_remote_path` goes to its only caller**, not to a library. It is the engine's containment rule for a remote worktree.
- **`GithubCredentialHandler` and the conversation-spawn handler stay in `tddy-toolcall`**, although the node map gives them to the api here. Neither row needs them once the socket suite is a wiring test. Their deep callers (`tddy-agent-launch`, `tddy-cli-sessions`, `tddy-coder`, `tddy-host-service`) can take them to the api with their own rows.
- **`asking_the_session_host` is deleted, not turned into a port.** A port for a constructor nobody calls would be new surface for a test.
- **Contract self-review:** the two deleted files are the two rows of `Rows cut`. The tables come from a grep of `tddy_core` over both packages' `src` and `tests`; every hit that is not a comment is in one. The guard result is in the PR.

## Risks

- `TDDY_SOCKET` and `GITHUB_TOKEN` are process-wide in the moved suite; it keeps `#[serial]`, and each file of a wiring-tests package is its own test binary.
- `tddy-core` re-exports `tddy-toolcall` and `tddy-changeset` whole, so an old path that still compiles does not prove a caller was repointed. The guard does.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
