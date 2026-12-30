# flat-t4 GR: the step runner and the session files leave tddy-graph for the workflow engine (#flat-t4 36)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `FlowRunner` and `FileSessionStorage`, the only behaviour in `tddy-graph`, move into `tddy-workflow-engine`, the only crate whose production code uses them.
- `tddy-graph` keeps the vocabulary: `Context`, `Graph`, the `Task`, `RunnerHooks` and `SessionStorage` ports, and `Session`. With no I/O and no engine left in it, its class becomes `contract`.
- No behaviour changes, no path a caller uses changes, and no injection is needed.

## Rows cut

P584 `tddy-changeset` -> `tddy-graph`, P597 `tddy-workflow-engine` -> `tddy-graph`, T72 `tddy-presenter` -> `tddy-graph`.

**Left out:** none. These are all the rows that name `tddy-graph`.

## Boundaries

- Classes: `tddy-changeset`, `tddy-workflow-engine` and `tddy-presenter` are deep modules and stay so. **`tddy-graph` changes from `deep_module` to `contract`**, in the commit that moves the behaviour out; the reason is under _Decisions_ and goes to § Corrections of the guide.
- Edges: none is added. `tddy-graph` loses `tddy-fs/contract` and ends with no in-repo production dependency. The three edges of the rows stay as Bazel edges, now to a contract, which a deep module may use.
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate: `tokio` is new only as a dev-dependency of `tddy-workflow-engine`, and is already in the workspace.
- Size (`lines.py`, production / tests): `tddy-graph` 624 / 281 before, about 440 / 20 after; `tddy-workflow-engine` 1,463 / 1,067 before, about 1,650 / 1,330 after. Treatment: none.
- Out of scope: the re-export modules of `tddy_workflow_engine::workflow` and the `tddy-core` facade above them (P98, P219 and n68).

## Placement

**Streak:** `#flat-t4` — node 36
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/graph-api`
**Why standalone:** it needs no other node.

## Dependencies

No behaviour need on an open node. No open PR of the streak (#1582, #1590, #1592 to #1596) touches `tddy-graph`, `tddy-workflow-engine`, `tddy-changeset` or `tddy-presenter`. Shared files:

| Node | Shared files | Order |
|---|---|---|
| #1582, #1590, #1592, #1593, #1596 | `tools/flat-dependencies/crates.json` (other rows) | whoever lands second rebases |
| any PR that changes a manifest | `Cargo.lock` | the same; the lock is made again by `//:crates_repin`, never merged by hand |

Needed by: n56 (`WorkflowRecipe` in an engine api names `Graph`, `Context` and `RunnerHooks`) and n68 (`tddy-workflow-recipes` off `tddy-core`).

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the three row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n56, n68

## Plan

### 1. Every use the three callers make of `tddy-graph`

From a grep of `tddy_graph` over `src` and `tests` of each package.

| Row | Use | Item | After |
|---|---|---|---|
| P584 | `src/changeset/merge.rs`, `src/branch_worktree_intent.rs`; `tests/{branch_worktree_intent_red,changeset_demo_workflow_acceptance,post_workflow_pr_elicitation_merge_red}.rs` | `context::Context` | unchanged |
| P584 | `src/session_context.rs` | `session::Session` | unchanged |
| T72 | `src/test_support.rs` (`#[cfg(test)]`) | `task::EndTask` | unchanged |
| P597 | `src/workflow/backend_invoke_task.rs` | `context::Context`, `task::{NextAction, Task, TaskResult}` | unchanged |
| P597 | `src/workflow/controller.rs` | `graph::Graph`; in its tests `task::EndTask` | unchanged |
| P597 | `src/workflow/mod.rs`, modules `context`, `graph`, `hooks`, `task` | glob re-exports | unchanged |
| P597 | `src/workflow/mod.rs`, module `session` | glob re-export | plus `FileSessionStorage` from this crate |
| P597 | `src/workflow/mod.rs`, module `runner` | glob re-export | `FlowRunner` from this crate |
| P597 | `src/workflow/engine.rs`, through those modules | `FlowRunner`, `FileSessionStorage`, `SessionStorage`, `Session`, `Context`, `ExecutionResult`, `ExecutionStatus`, `Graph`, `RunnerHooks` | unchanged |
| P597 | `tests/workflow_reexport_shim.rs` | `graph::{Graph, GraphBuilder}`, `task::EndTask` | unchanged |

`tddy-changeset` and `tddy-presenter` need no edit.

### 2. What moves to `tddy-workflow-engine`

Verbatim, with `crate::…` becoming `tddy_graph::…`.

- `tddy-graph/src/runner.rs` -> `src/workflow/flow_runner.rs`, with its eight unit tests and their `RecordingHooks`:

```rust
pub struct FlowRunner { /* graph, storage, hooks: private */ }
impl FlowRunner {
    pub fn new(graph: Arc<Graph>, storage: Arc<dyn SessionStorage>) -> Self;
    pub fn new_with_hooks(graph: Arc<Graph>, storage: Arc<dyn SessionStorage>, hooks: Option<Arc<dyn RunnerHooks>>) -> Self;
    pub async fn run(&self, session_id: &str) -> Result<ExecutionResult, Box<dyn std::error::Error + Send + Sync>>;
}
```

- `FileSessionStorage` of `tddy-graph/src/session.rs` -> `src/workflow/file_session_storage.rs`:

```rust
pub struct FileSessionStorage { /* base_dir, fs: private */ }
impl FileSessionStorage {
    pub fn with_fs(base_dir: PathBuf, fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> Self;
}
// impl SessionStorage for FileSessionStorage
```

- `src/workflow/mod.rs`: two private modules, and

```rust
pub mod runner {
    pub use crate::workflow::flow_runner::FlowRunner;
}
pub mod session {
    pub use crate::workflow::file_session_storage::FileSessionStorage;
    pub use tddy_graph::session::*;
}
```

The files must not be called `runner.rs` and `session.rs`: `the_never_compiled_workflow_files_are_gone` in `tddy-core/tests/core_facade_shape.rs` refuses those names under `src/workflow/`.

So `tddy_core::workflow::{runner, session}` keep resolving for `tddy-coder`, `tddy-presenter`, `tddy-workflow-recipes`, `tddy-integration-tests` and `tddy-core`'s path suite, and `WorkflowEngine::with_fs` keeps its signature at each of its call sites.

### 3. What stays in `tddy-graph`

`context` (`Context`), `graph` (`Graph`, `GraphBuilder`, `ElicitationEvent`, `ExecutionStatus`, `ExecutionResult`), `hooks` (`RunnerHooks`), `task` (`Task`, `NextAction`, `TaskResult`, `EndTask`, `EchoTask`, `FailingTask`, `WaitingTask`), and `session` (`Session`, `workflow_engine_storage_dir`, `WORKFLOW_ENGINE_STORAGE_SUBDIR`, and the port):

```rust
#[async_trait::async_trait]
pub trait SessionStorage: Send + Sync {
    async fn save(&self, session: &Session) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
    async fn get(&self, session_id: &str) -> Result<Option<Session>, Box<dyn std::error::Error + Send + Sync>>;
    async fn delete(&self, session_id: &str) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
}
```

`tests/fs_port.rs` and the `Context` merge test stay.

### 4. Manifests and records

- `tddy-graph`: `Cargo.toml` drops `tddy-fs-contract`, `tokio` (both entries) and `uuid`; `BUILD.bazel` drops its `deps`. `tddy-fs-testing` stays as a dev-dependency.
- `tddy-workflow-engine`: `Cargo.toml` gives `tddy-fs-contract` the feature `tokio` (`AsyncFs`; Bazel already builds it so) and adds the dev-dependency `tokio` with `rt-multi-thread` and `macros`. `BUILD.bazel` does not change.
- `Cargo.lock` by `scripts/bazel-run.sh run --run_under=/usr/bin/env //:crates_repin`, checked by `bun scripts/cargo-lock.ts`.
- `crates.json`: `tddy-graph` becomes `contract` with a new note. `docs/dev/guides/flat-dependencies.md` § Corrections: an entry with the reason and the three rows.
- `tddy-graph/docs/code-issues/complexity-runner-run.md` moves to `tddy-workflow-engine/docs/code-issues/` with its new location. The finding stays open.
- Comments that call `FlowRunner` `tddy-graph`'s: `tddy-coder/src/run.rs:3706` and `tddy-coder-cli/tests/free_prompting_plain_mode_acceptance.rs:8`. At wrap, `tddy-workflow-engine`'s README and architecture doc.

### 5. Gates

Guard; `-Dwarnings` builds and all tests of `tddy-graph` and `tddy-workflow-engine`; the unit tests of `tddy-changeset` and `tddy-presenter`; `tddy-core`'s `core_facade_shape` and `core_facade_paths`; in `tddy-integration-tests` the suites `workflow_graph`, `acceptance_tdd_graph_engine` and `changeset_failed_on_task_error`, which drive the moved types on disk.

## Decisions

- **The behaviour moves to its only production user; it does not go behind ports** (the fork in the node map, which proposed storage and runner ports). With ports, `WorkflowEngine::with_fs` could no longer build its runner. The implementation would have to be passed in at every call site: eight are under `src/` in `tddy-coder` and `tddy-presenter`, deep modules that would need it from their own hosts, and 96 are in tests. P597 would then wait for n54. The storage port, `SessionStorage`, exists already and stays.
- **`tddy-graph` becomes a contract; it does not get an `api/`.** After the move an implementation target would hold nothing but a re-export of its api. The guide's rule 4 fits: vocabulary several deep modules share goes down to a library or a contract. Rejected: `tddy-graph/api` with a path change in 11 files, for the same graph. If the orchestrator prefers it, commit 2 stays as it is and only § 2 to § 4 change.
- **The class follows the code and is not what cuts the rows.** The guide forbids a class change that only makes a violation disappear. The operator made `tddy-graph` a deep module on 2026-12-25 because "`Session::new` builds `AsyncFs` over `DiskFs` and persists graph sessions to disk". #1371 took `DiskFs` out, and this node takes the persistence and the run loop out. What is left is port traits, values and their methods, plus tasks that return a constant or echo a value; `tddy-task/contract` holds a fake of its port in the same way. The class changes in the same commit as the move, never before it.
- **`Context` stays a value.** It shares a map between its clones, as it does today, and its owner is the session that holds it. The crate has no process-wide state.
- **The existing re-export modules stay.** No new one is added. Removing them means about 200 path changes in five packages, which is the work of n56, n68 and P98.
- **`FlowRunner::run` moves verbatim.** It is over the length and nesting limits (its record moves along). Splitting it here would hide a behaviour change inside a move.
- **Contract self-review:** the three deleted files are the three rows of `Rows cut`, and no other row names `tddy-graph`. The table in § 1 holds every hit of `tddy_graph` in the three callers that is not a comment, tests included. The guard fails on `tddy-changeset`, `tddy-workflow-engine` and `tddy-presenter` (tests only) -> `tddy-graph`, and on nothing else. A trial with the planned class, not committed, passes it. That trial also shows that the guard cannot see whether the behaviour has left, so a reviewer has to check § 2 in the diff.

## Risks

- A contract is rebuilt under everything that uses it. `tddy-graph`'s sources have changed in three PRs since the crate was made (#261 added `Graph::successors`; #1057 and #1371 were structural), and the run loop, the part most likely to change, is what leaves.
- `tddy-core` re-exports `tddy-workflow-engine` by glob, so a missing `FlowRunner` or `FileSessionStorage` shows up only in `tddy-core`'s path suite and the integration tests. Both are in the gates.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [x] `/green`: implement per `## Plan`, guard green, scoped builds and tests passed (guard 4/4; all tests of `tddy-graph` and `tddy-workflow-engine`; the `tddy-changeset`, `tddy-presenter`, `tddy-core` and `tddy-integration-tests` targets of `## Plan` § 5). `scripts/cargo-lock.ts` was not run on the host (no `bun`)
- [ ] `/validate-changes`, then `/pr-wrap`
