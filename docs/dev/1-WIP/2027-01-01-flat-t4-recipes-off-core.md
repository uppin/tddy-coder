# flat-t4 n68: the workflow recipes off tddy-core (#flat-t4 68)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-workflow-recipes` names the crates that own what it uses: contracts, interfaces and one library. It stops naming `tddy-core`.
- What it used of other modules' implementations is given to it: the engine hands a recipe the tasks that invoke a backend, and the wiring
  hands it what sets up a session's worktree.
- Helpers that only the recipes use move into the recipes crate.
- Recipes, prompts, graphs, files on disk and RPCs behave as before.

## Rows cut

| Row | From | To |
|---|---|---|
| P400 | `tddy-workflow-recipes` | `tddy-core` |

## What the map said, and what is true on `2624322c1`

The map: "39 files; `BackendInvokeTask` and the sinks need n56". n36 (#1597), n37 (#1605), n56 (#1609) and n59 (#1602) have all landed.

- `tddy_core` is named in 40 files of `src/`, in 18 files of `tests/`, and in 3 of `whole/wiring-tests`. `api/` does not name it.
- **Nothing blocks the node, but the predecessors delivered less than the map hoped.** n56 gave the *presenter* ports
  (`WorkflowEngines`, `WorkflowRuns`). `BackendInvokeTask`, the output sinks and the worktree setup still exist only as implementations, so
  this node defines those three ports itself.

Most names already have an owner a deep module may depend on, and need only a `use` edit:

| `tddy_core::…` | Owner |
|---|---|
| `workflow::{context, graph, hooks, task}` (`Context`, `Graph`, `GraphBuilder`, `ElicitationEvent`, `RunnerHooks`, `Task`, `TaskResult`, `NextAction`, `EndTask`) | `tddy_graph` (contract) |
| `GoalId`, `WorkflowState`, `GoalHints`, `PermissionHint`, `presenter::WorkflowEvent`, `ProgressEvent`, `ClarificationQuestion`, `QuestionOption` | `tddy_workflow` (contract) |
| `workflow::recipe::{WorkflowRecipe, WorkflowEventSender}` | `tddy_workflow_engine_api` |
| `backend::{CodingBackend, InvokeRequest, InvokeResponse, SessionMode}` | `tddy_agent_backend_api` |
| `toolcall::{take_submit_result_for_goal, SubmitResultChannel}` | `tddy_toolcall_api` |
| `error::{WorkflowError, BackendError, ParseError}`, `output::{SESSIONS_SUBDIR, default_tddy_data_dir}` | `tddy_session_store_api` |
| `changeset::{Changeset, ChangesetWorkflow, DiscoveryData, SessionEntry, BranchWorktreeIntent, update_state, get_session_for_tag}`, `session_lifecycle::resolve_effective_session_id`, `read_changeset_on`, `write_changeset_on`, `create_session_dir_in_on` | `tddy_changeset_api` |

These have none, and are the work of this node:

| `tddy_core::…` | Implemented in | Used by the recipes in | Treatment |
|---|---|---|---|
| `workflow::task::BackendInvokeTask` | `tddy-workflow-engine` | 7 files, 29 calls | port `GoalTasks` (§ 1) |
| `workflow::{set_sinks, clear_sinks}` | `tddy-workflow-engine` | the 7 hooks files | hooks return their sinks, the runner installs them (§ 2) |
| `workflow::{get_agent_sink, get_progress_sink}` | `tddy-workflow-engine` | `tdd/plan_task.rs` | `GoalTasks::task_sinks` (§ 1) |
| `setup_worktree_for_session_with_optional_chain_base` | `tddy-session-worktree` | `tdd/hooks_common.rs`, for 4 recipes | port `SessionWorktreeSetup` (§ 3) |
| `workflow::{find_git_root, prepend_context_header}`, `changeset::resolve_model`, `classify_rust_source_path` | `tddy-workflow-engine`, `tddy-changeset` | 4, 3 and 1 files; no other production caller | move into the recipes crate (§ 4) |
| `changeset::append_session_and_update_state` | `tddy-changeset` | 2 files | moves to `tddy-changeset/format`, beside `update_state` (§ 4) |
| `StubBackend`, `MockBackend`, `FlowRunner`, `FileSessionStorage`, `orchestration_system_prompt` | implementations | tests only | those tests go to the wiring part (§ 5) |

## How large it is

| Edit | Places |
|---|---|
| `use` lines and paths in the recipes crate | 40 files of `src/`, 10 of the 18 test files (the other 8 move and keep their paths) |
| Calls and definitions of `build_graph`, and of the three public graph functions | 12 implementations, 2 production callers outside the crate (`engine.rs`, `session_toolcall.rs`), 15 test calls, 9 calls in `tddy-integration-tests` |
| Constructors of `TddRecipe`, `BugfixRecipe`, `TddSmallRecipe`, `MergePrRecipe`, their hooks, the two resolver functions and `RecipeManifests` | about 60 outside the package in 27 files (31 in 10 files of `tddy-integration-tests`, 13 in 4 files of `tddy-coder`), about 90 inside it |
| Sink types | 8 files of `tddy-agent-backend`, 4 of the engine, 1 each of `tddy-discovery` and `tddy-integration-tests` |

The compiler names every one of them.

Lines by `lines.py`, production / tests: recipes 8,759 / 4,952 before, about 8,960 / 4,100 after; engine 1,683 / 1,440 before, about 1,560 /
1,150 after. The recipes stay under 9,000, but only just: the next feature there plans a split (`parser/` with `schema*` is the natural part).

## Boundaries

- Edges the recipes gain, all allowed: `tddy-agent-backend/api`, `tddy-changeset/api`, `tddy-changeset/format` (library), `tddy-graph`
  (contract), `tddy-session-store/api`, `tddy-session-worktree/api`, `tddy-toolcall/api`, `tddy-workflow-engine/api`.
- Other edges gained: `tddy-graph` → `tddy-workflow` (contract → contract); `tddy-coder`'s tests → `tddy-changeset/format`;
  `tddy-service/whole/wiring-tests` → `tddy-session-worktree`; `whole/wiring-tests` of the recipes → what its new suites need.
- No new crate, part, external crate, allowlist row, re-export or stub.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.
- `tddy-coder`, `tddy-cli-sessions` and the wiring-only test parts go on naming `tddy-core`: rows P77 and P59, and n87.

## Placement

**Streak:** `#flat-t4`, node 68
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/recipes-off-core`

## Dependencies

None on an API. Shared files with the PRs in flight:

| PR | Shared files |
|---|---|
| #1670 (n67, being built) | `packages/tddy-daemon/src/runtime/mount_host.rs` (it edits `.with_coding_agent_launcher(…)`; this edits the two `RecipeManifests`, other lines) and `Cargo.lock`. Nothing in `tddy-coding-subagent`, `tddy-session-agents`, the source of `tddy-session-lifecycle`, or the test parts of `tddy-daemon-rpc` |
| #1686 (n39b) | `mount_host.rs`, and in `tddy-session-lifecycle/whole/` the files that build `RecipeManifests`: `jail-tests/tests/claude_jail_support/mod.rs`, `tools-cli-tests/tests/cli_spec_features_acceptance.rs`, `wiring-tests/tests/managed_codebase_workflow_acceptance.rs` |
| #1687 (n46b) | `mount_host.rs`, `packages/tddy-cli-sessions/` (manifest; not `session_toolcall.rs`) |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `tools/flat-dependencies/allowlist/P400.json` is deleted.
- [x] `//tools/flat-dependencies:all` on commit 2: `guard_test` fails on exactly this edge, `tddy-workflow-recipes` → `tddy-core`, in the crate and its
  test targets. `api_diamond_wiring_test`, `api_unit_tests_test` and `lines_test` pass.
- No stubs are pushed.

## Green wave

Can start now. Best after #1670 has landed, so `mount_host.rs` and `Cargo.lock` are resolved once. It may run beside #1686; whichever lands
second re-makes three one-line edits. One lane, in the order of the plan: the moves first, on a tree that compiles, then the ports.

## Plan

### 1. `tddy-workflow-engine/api`: the engine's tasks as a port

New file `api/goal_tasks.rs`, re-exported from `api/mod.rs` as its siblings are:

```rust
/// What the engine gives a recipe to build its graph from.
pub trait GoalTasks: Send + Sync {
    /// The task that invokes `backend` for `goal_id`, with the hints, submit key and submit policy `recipe` states for it.
    fn backend_invoke(
        &self,
        id: &str,
        goal_id: GoalId,
        recipe: Arc<dyn WorkflowRecipe>,
        backend: Arc<dyn CodingBackend>,
        fs: Arc<dyn Fs>,
    ) -> Arc<dyn Task>;

    /// The sinks of the task that is running on the calling thread.
    fn task_sinks(&self) -> TaskSinks;
}
```

`WorkflowRecipe::build_graph` gains it as its last parameter:

```rust
fn build_graph(&self, backend: Arc<dyn CodingBackend>, fs: Arc<dyn Fs>, tasks: Arc<dyn GoalTasks>) -> Graph;
```

In the engine, `EngineGoalTasks` (a unit struct, in `workflow/goal_tasks.rs`) implements it over `BackendInvokeTask::from_recipe` and the
thread's sinks. `BackendInvokeTask` does not change.

`AgentOrchestrationStart.graph: Arc<Graph>` becomes `backend: Arc<dyn CodingBackend>`: the engine builds the graph it controls, so the presenter,
a deep module that holds no `GoalTasks`, stops building one (`agent_session_runner.rs`).

Callers of `build_graph` outside the recipes: `engine.rs` (passes `EngineGoalTasks`), `engines.rs` (the new call), `session_toolcall.rs` in
`tddy-cli-sessions` (`tddy_core::workflow::goal_tasks::EngineGoalTasks`, under P59). Other implementations of the trait, which ignore the
argument: `presenter_test_recipe.rs`, `agent_session_transitions.rs`, `one_goal_recipe.rs`, and the test recipes in `controller.rs` and
`engines.rs`.

In the recipes, each `Arc::new(BackendInvokeTask::from_recipe(…))` becomes `tasks.backend_invoke(…)` with the same arguments.
`build_tdd_workflow_graph`, `build_full_tdd_workflow_graph`, `build_tdd_small_workflow_graph` and `PlanTask::new` take
`tasks: Arc<dyn GoalTasks>` last; `PlanTask` asks it for its two sinks.

### 2. The sinks: a hook offers them, the runner installs them

`AgentOutputSink` and `ProgressSink` move from `tddy-agent-backend/api/backend.rs` to the new `tddy-workflow/src/sinks.rs`, beside
`ProgressEvent`, which is all they name. There:

```rust
/// Where the output and the progress of a running task go.
#[derive(Clone, Debug, Default)]
pub struct TaskSinks {
    pub agent_output: Option<AgentOutputSink>,
    pub progress: Option<ProgressSink>,
}
```

`RunnerHooks` in `tddy-graph`:

```rust
/// Called immediately before `task.run`. The sinks it returns are the running task's, until the task returns; with `None` the thread's
/// sinks are left as they are.
fn on_enter_task(&self, _task_id: &str, _context: &Context) -> Option<TaskSinks> { None }
```

`FlowRunner::run` installs what `on_enter_task` returned, and clears it after the task, whether the task succeeded or failed, before
`on_exit_task`. The seven recipe hooks return their sinks and lose their `on_exit_task`. The thread-local state and its functions stay in the
engine, and no recipe reaches them.

Callers that import the two types from `backend` import them from `tddy_workflow::sinks`. `backend.rs` imports them privately: no re-export.

### 3. `tddy-session-worktree/api`: the setup as a port

In `api/session_worktrees.rs`:

```rust
/// Sets up the worktree of one session, for a caller that needs no more of its worktrees.
pub trait SessionWorktreeSetup: std::fmt::Debug + Send + Sync {
    /// Create the session's worktree, or reuse the one it has, from `optional_chain_base_ref`, or from the repository's default
    /// integration base when there is none.
    fn set_up_with_optional_chain_base(
        &self,
        repo_root: &Path,
        session_dir: &Path,
        optional_chain_base_ref: Option<&str>,
    ) -> Result<PathBuf, String>;
}
```

`GitSessionWorktrees` implements it over the free function. `src/session_worktrees.rs` gains its constructor as a function:

```rust
pub fn git_session_worktree_setup(
    git: GitProgram,
    plumbing: Arc<dyn GitPlumbing>,
    fs: Arc<dyn Fs>,
) -> Arc<dyn SessionWorktreeSetup>
```

In the recipes, `worktrees: Arc<dyn SessionWorktreeSetup>` replaces the `git` and `plumbing` that served nothing else:

| Constructor | Before | After |
|---|---|---|
| `TddRecipe::new`, `TddSmallRecipe::new`, `BugfixRecipe::new` | `(git, plumbing, fs)` | `(worktrees, fs)` |
| `MergePrRecipe::new` | `(git, plumbing, fs)` | `(git, worktrees, fs)`: its diff context still runs git |
| their hooks' `new`, `with_event_tx`, `with_event_tx_optional` | `git, plumbing, …` | `worktrees, …` (`MergePrWorkflowHooks`: `git, worktrees, …`) |
| `resolve_workflow_recipe_from_cli_name`, `workflow_recipe_and_manifest_from_cli_name` | `(git, plumbing, name, fs)` | `(git, worktrees, name, fs)` |

The ports `WorkflowRecipes` and `SessionArtifactManifests` keep their signatures, so `tddy-agent-launch`, `tddy-session-files`,
`tddy-session-split` and `tddy-session-lifecycle` do not change. Their adapter is told how to make the setup from what those ports pass:

```rust
/// Makes the worktree setup of a recipe that runs `git` through `plumbing` over `fs`.
pub type WorktreeSetupFactory = fn(GitProgram, Arc<dyn GitPlumbing>, Arc<dyn Fs>) -> Arc<dyn SessionWorktreeSetup>;

pub struct RecipeManifests {
    pub worktrees: WorktreeSetupFactory,
}
```

The wiring fills it with `tddy_session_worktree::git_session_worktree_setup`: `mount_host.rs` twice, and the four wiring test parts.
`RunGit` in `tddy-coder` gains the same field `worktrees: WorktreeSetupFactory`, filled by `tddy-coder-cli/src/main.rs` and
`tddy-demo/src/main.rs`, and `disk_recipe` calls it. There is no default: a place that does not fill it does not compile.

Test call sites outside the package wrap the arguments they pass today: `git_session_worktree_setup(git, plumbing, fs)`. Those of
`tddy-coder`, `tddy-coder-cli`, `tddy-tui-testkit`, `tddy-livekit-compat-tests` and `tddy-integration-tests` reach it through the `tddy_core`
they already have.

### 4. Code that moves

Plans, in this order: `/home/coder/flat-t4-notes/n68/plan-1-tests.jsonl`, `plan-2-gather.jsonl`, `plan-3-crates.jsonl`. They were rehearsed
on the code of this base and the rehearsal was discarded:

| Plan | Result |
|---|---|
| 1 | `check --deep`: no findings, once the grouped `use` of four suites is split (step 1). Not applied |
| 2 | applied, 4 of 4; the tree built afterwards and no caller outside the two crates was edited |
| 3 | on the tree of plan 2, `check --deep`: no findings. Not applied: its compile gate will fail, see step 4 |

Steps. Run each plan from a clean tree, with `snapshot`, `check --deep`, `apply`, and commit after each:

1. By hand, write `use tddy_workflow_recipes::{a, b}` one per line in `backend_invoke_no_tddy_tools_submit.rs`, `merge_pr_recipe_acceptance.rs`,
   `plan_task_submit_retry.rs` and `tdd_small_acceptance.rs`. The engine refuses a group: "reaches several modules … write one `use` per path".
2. Plan 1. If it hangs at the second move (`docs/dev/todo/2027-01-01-restructure-test-binary-apply-hangs-in-rust-analyzer.md`), run it one line at a time.
3. Plan 2. It uses `reexport: outside`: with `none` the engine writes `use tddy_changeset::…` into packages that do not declare that crate,
   and the build fails. Then by hand, the inline modules `relocation_tests` and `context_header_tests` go to the end of the two new files: `move_item`
   refuses a module and `reparent_module` refuses an inline one.
4. Plan 3. The facades in the crates left behind get re-pointed at the recipes crate, which depends on them, so the compile gate reports a cycle.
   By hand, delete these `pub use` lines and the edges to `tddy-workflow-recipes` that the engine wrote into the manifests and `BUILD.bazel` of
   `tddy-changeset` and `tddy-workflow-engine`:
   - `tddy-changeset/src/lib.rs`: `resolve_model`, `append_session_and_update_state`, `classify_rust_source_path`, `RustSourcePathKind`
   - `tddy-changeset/src/changeset/merge.rs`: `resolve_model`, `append_session_and_update_state`
   - `tddy-workflow-engine/src/lib.rs`: `find_git_root`
   - `tddy-workflow-engine/src/workflow/mod.rs`: `find_git_root`, `build_context_header_on`, `prepend_context_header`

   Callers then name the new owner: `crate::…` in the recipes.

| What | From | To | How |
|---|---|---|---|
| 8 test binaries (§ 5) | recipes `tests/` | recipes `whole/wiring-tests/tests/` | plan 1, `move_test_binary_to_crate` |
| `find_git_root`, `copy_dir_recursive`, `relocate_session_dir`, `mod relocation_tests` | engine `workflow/mod.rs` | recipes `src/session_dir_relocation.rs` | plan 2 `move_item` into a module, the test module by hand, plan 3 `move_module_to_crate` |
| `build_context_header_on`, `prepend_context_header`, `mod context_header_tests` | engine `workflow/mod.rs` | recipes `src/context_header.rs` | the same |
| `resolve_model` | `tddy-changeset` `changeset/merge.rs` | recipes `src/goal_model.rs` | plans 2 and 3 |
| `append_session_and_update_state` | `tddy-changeset` `changeset/merge.rs` | `tddy-changeset/format` `src/session_entries.rs` | plans 2 and 3 |
| module `source_path`, with its tests | `tddy-changeset` | recipes `src/source_path.rs` | plan 3 |
| `AgentOutputSink`, `ProgressSink` with their impls | `tddy-agent-backend/api/backend.rs` | `tddy-workflow/src/sinks.rs` | by hand, if the engine refuses: a move of items out of an `api/` is a known gap of it |
| the test `orchestration_system_prompt_describes_transition_and_subagent_protocol` | recipes `src/tdd/mod.rs` | `whole/wiring-tests/tests/orchestration_prompt.rs` | by hand: a test out of a unit test module into a test binary has no operation |

Plan 3 anchors files that plan 2 creates, so they are separate runs. Each hand move records the engine's refusal here; one that no
`docs/dev/todo/` entry covers gets its own.

`workflow_reexport_shim.rs` names `find_git_root` in a comment. Callers of the moved functions in tests name the new owner:
`worktree_acceptance.rs`, `workflow_artifacts_acceptance.rs`, `red_markers_production_only.rs`, `demo_integration.rs` (all in
`tddy-integration-tests`), and one unit test in `tddy-coder/src/run.rs`.

### 5. Suites

To `whole/wiring-tests`, because they run a real backend, runner or task. 35 tests, every name kept:

| File | Tests | Needs |
|---|---|---|
| `backend_invoke_no_tddy_tools_submit.rs` | 9 | `BackendInvokeTask` |
| `bugfix_interview_acceptance.rs` | 4 | `StubBackend` |
| `free_prompting_agent_invoke.rs` | 1 | `StubBackend`, the engine's task |
| `merge_pr_recipe_acceptance.rs` | 6 | `StubBackend` |
| `plan_task_submit_retry.rs` | 2 | `MockBackend` |
| `review_recipe_unit.rs` | 7 | `StubBackend` |
| `tdd_interview_acceptance.rs` | 3 | `MockBackend`, `FlowRunner`, `FileSessionStorage` |
| `tdd_small_acceptance.rs` | 3 | `StubBackend` |

`tddy_rust_crate` globs `tests/`, so no target is written by hand; the part's `dev_deps` and `Cargo.toml` gain `tddy-testing-commons`,
`pretty_assertions` and the like only where a moved file names them. Show each of the 35 names in the Bazel test output after the move.

Unit tests that stay: the graph tests in `bugfix/mod.rs` and `tdd_small/graph.rs` only need a backend nobody invokes. A `#[cfg(test)]` module
`src/test_support.rs` gives them one, a `GoalTasks` whose tasks are `EndTask`s, and a `SessionWorktreeSetup` that panics when called, as
`no_git_plumbing()` does today. The ten test files that stay share the last one from `tests/support/mod.rs`.

`recipe_hook_on_enter_exit_sinks.rs` stays and asserts what the hooks now promise: the sinks `on_enter_task` returns deliver to the channel, and the
default returns none. That they are installed and cleared is the runner's promise, tested there.

### 6. Names

The `use` lines and paths of the table above, in `src/` and the ten test files. No body changes place. By `repoint_facade_imports`, one
line per file: since #1692 it follows `tddy_core`'s facades and takes test files. Add the new crates to the manifests and `BUILD.bazel` first, since it leaves
a path to an undeclared crate as written, with a note. It does not read an `api/`, so what those paths miss is by hand. Not rehearsed.

`writer.rs` re-exports `default_tddy_data_dir`, `SESSIONS_SUBDIR` and the session-directory creators today; the lines stay and name the owner.

Manifests: `//packages/tddy-core` leaves `BUILD.bazel`, `BUILD.yaml` and `Cargo.toml` of the recipes. `Cargo.toml` gets the packages that stand for the
interfaces, with the usual comment.

### 7. New tests

| Test | Where |
|---|---|
| the sinks a hook offers are the thread's while its task runs, and are gone after it | `flow_runner.rs` unit tests |
| they are gone after a task that fails | same |
| a hook that offers none leaves the thread's sinks alone | same |
| a goal task carries the recipe's hints and submit key to the backend | engine unit tests, `goal_tasks.rs` |
| `acceptance-tests` sets the worktree up from the repository root and the session's chain base, and switches to it | recipes `tests/worktree_setup_port.rs`, with a recording double |
| a refused setup fails the goal with its reason | same |
| the `stub` backend asks for no worktree | same |

`git_session_worktree_setup` is covered by the suites of `tddy-session-worktree/whole/wiring-tests`: one of them calls it in place of the function.

### 8. Docs

`packages/tddy-workflow-engine/docs/architecture.md` and its `README.md`, the recipes' `README.md` (by changeset), the notes of `tddy-graph` and
`tddy-workflow` in `crates.json`, `docs/ft/coder/discovery-agent.md` where it describes the sinks; `docs/dev/changesets/` and package changelog
entries at the wrap.

### Tests to run before a push

`//tools/flat-dependencies:all`, and `:all` of `tddy-workflow-recipes`, its `whole/wiring-tests`, `tddy-workflow-engine`, `tddy-graph`, `tddy-workflow`,
`tddy-changeset`, its `format`, `tddy-session-worktree`, its `whole/wiring-tests`, `tddy-agent-backend`, `tddy-presenter`, `tddy-cli-sessions`,
`tddy-discovery`, `tddy-coder`, `tddy-integration-tests` and `tddy-core` (its shape tests). Build only: the test targets of `tddy-coder-cli`,
`tddy-tui-testkit`, `tddy-livekit-compat-tests`, `tddy-demo`, `tddy-daemon`, the wiring parts of `tddy-service`, `tddy-session-files` and
`tddy-session-lifecycle`.

## Decisions

- **One PR, not a preparation PR and a cut.** The row goes only when the last of the three ports is in; a PR with two of them would change the
  same call sites and cut nothing. Alternative: § 4 alone first. It is the one clean seam, and the builder may split there if review asks.
- **`build_graph` takes the tasks; recipes do not hold them.** Only the engine and two others build a graph, and recipes are constructed in far more places.
  `FreePromptingRecipe` stays a unit struct.
- **Hooks return their sinks.** The alternative, a sink port held by each hook, adds a parameter to every hook constructor and leaves global state
  settable from outside the engine. It costs the move of two types to `tddy-workflow`; they are values over `ProgressEvent`, so they fit a contract.
- **`on_exit_task` stays in the trait** with no override left in production: the runner's contract for it has six tests, and removing it is not this row.
- **`SessionWorktreeSetup` is its own trait**, not a fifth method of `SessionWorktrees`: the recipes need none of the other four, and the two fakes of
  that trait stay as they are.
- **A factory in `RecipeManifests`**, as n33b did for the token service: the resolver ports pass git and plumbing per call, and changing them would
  reach four more deep modules.
- **Helpers move to their only production user.** `resolve_model` is a precedence rule of the recipes, so it does not go to the format library.
  `append_session_and_update_state` records a session as `update_state` records a state, so it goes beside that.
- **`relocate_session_dir` moves though nothing calls it.** It is marked for `PlanTask`, which lives in the recipes, and it is the other user of
  `find_git_root`. Deleting it with its tests would be a decision about a feature, not about this edge.
- **`reexport: outside` in plan 2, not `none`.** Tried both; only `outside` leaves a tree that builds. Its facades live for two commits of this PR.
- **The contract needed no acceptance tests of its own.** The behaviour stays; the guard is the failing test, and § 7 lists what is added with the code.
- **The wiring tests keep `tddy_core` paths.** The part is wiring and has no row; n87 clears those.

## TODO

- [ ] Plans 1 to 3 applied, hand moves recorded
- [ ] § 1 to § 3, then § 6
- [ ] New tests, suites shown to run, test names compared before and after
- [ ] Guard green with `P400.json` absent
- [ ] Docs, wrap
