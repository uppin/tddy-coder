# flat-t4 RA: the presenter off the workflow engine, the log sink and the agent skills (#flat-t4 56)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- New `tddy-workflow-engine/api`: the `WorkflowRecipe` trait, a port that builds engines and answers the engine's questions about a recipe, and a port for one engine's runs.
- New `tddy-log/api`: a port for the two operations that point the process's log output into a session directory.
- New library part `tddy-agent-skills/start-slash`: the grammar of `/start-<recipe>`.
- `tddy-presenter` uses only these. Whoever builds a `Presenter` passes the engine and the log sink in.

## Rows cut

P215 `tddy-presenter` -> `tddy-agent-skills`, P219 `tddy-presenter` -> `tddy-workflow-engine`, P590 `tddy-presenter` -> `tddy-log`.

None is left out. These are the presenter's only rows, so it has no deep dependency afterwards.

## Boundaries

- Classes: `tddy-presenter`, `tddy-workflow-engine`, `tddy-log` and `tddy-agent-skills` are deep modules and stay so. Two new packages, each with a row in `crates.json`, a `members` entry in the root `Cargo.toml` and an entry in the root `BUILD.bazel`:
  - `tddy-agent-skills/start-slash`, **library**: string parsing and constants, no state, no I/O.
  - `tddy-presenter/whole/wiring-tests`, **wiring node (tests only)**.
- New edges. None goes from a deep module to the implementation of another, and no allowlist row is added.
  - `tddy-workflow-engine/api` -> `tddy-agent-backend/api`, `tddy-changeset/api`, `tddy-toolcall/api` (interfaces), `tddy-fs/contract`, `tddy-graph`, `tddy-workflow` (contracts)
  - `tddy-log/api` -> `tddy-fs/contract`
  - `tddy-presenter` -> `tddy-workflow-engine/api`, `tddy-log/api`, `tddy-agent-skills/start-slash`, `tddy-graph` (today a dev-dependency)
  - `tddy-agent-skills`, `tddy-tui`, `tddy-coder`, `tddy-workflow-recipes` -> `tddy-agent-skills/start-slash`
  - `tddy-presenter/whole/wiring-tests` -> `tddy-presenter`, `tddy-workflow-engine`, `tddy-log`, and the interfaces and contracts its suite names
- No interface circle: none of the three interfaces above reaches the engine.
- No new external crate. `tddy-workflow-engine/api` names `async-trait` and `serde_json`, which the crate has; `tddy-log/api` names none.
- Size (`lines.py`, production / tests): `tddy-presenter` 3,842 / 1,392; `tddy-workflow-engine` 1,653 / 1,325, of which about 150 lines move to its api; `tddy-log` 599 / 365; `tddy-agent-skills` 473 / 103, of which about 100 move to the part; `tddy-coder` 6,671 / 9,101. Treatment: none.
- `workflow_runner.rs` and `tddy-coder/src/run.rs` have an oversized-file record. Neither grows: a parameter is replaced, none is added, and `tddy-coder`'s helper is a file of its own.
- Out of scope: P77 (`tddy-coder`), P400 (`tddy-workflow-recipes`), P59 (`tddy-cli-sessions`), P242 (`tddy-service`), P385 (`tddy-tui`), all edges to `tddy-core`, and P94, P98, P587, P91 (`tddy-core`'s own).

## Placement

**Streak:** `#flat-t4` — node 56
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/workflow-engine-api`
**Why standalone:** what it needs has landed.

## Dependencies

- #1597 (n36), landed: `tddy-graph` is a contract, so the api may name `Graph`, `Context`, `RunnerHooks`, `Session` and `ExecutionResult`.
- #1603 (n50), landed, is not needed: nothing here names `tddy-spawn`.

Open PRs that touch the same files; whoever lands second merges:

| PR | Overlap |
|---|---|
| #1606 (n57) | `tddy-cli-sessions/src/session_toolcall.rs`, `tddy-coder/src/run.rs`, `crates.json`: different lines |
| #1605 (n37) | `tddy-workflow-recipes`' `BUILD.bazel` and `Cargo.toml`. No type is in both; see Decisions for the recipe names |

Needed by: n68 (P400) and n37b (P36).

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the three row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 2
**Greenable independently:** yes
**Blocks:** n68, n37b

## Plan

### 1. `tddy-workflow-engine/api`

Built as the guide says: `has_api = True`, `pub use tddy_workflow_engine_api::api;` in `src/lib.rs`.

- `recipe.rs`: `WorkflowEventSender` and `WorkflowRecipe`, moved with every method and signature except two:

```rust
fn orchestration_system_prompt(&self, current: &GoalId) -> String;
fn orchestration_hints(&self, current: &GoalId) -> GoalHints;
```

  Those two compose the agent-driven session's prompt and permissions. They become free functions in the engine (§2). The defaults that stay answer a constant, or another method of the same trait.

- `engines.rs`

```rust
pub type WorkflowRunError = Box<dyn std::error::Error + Send + Sync>;

pub trait WorkflowEngines: Send + Sync {
    /// WorkflowEngine::with_fs
    fn engine(
        &self,
        recipe: Arc<dyn WorkflowRecipe>,
        backend: SharedBackend,
        storage_dir: PathBuf,
        hooks: Option<Arc<dyn RunnerHooks>>,
        fs: Arc<dyn Fs>,
    ) -> Arc<dyn WorkflowRuns>;

    /// workflow::start_goal_for_session_continue
    fn start_goal_for_session_continue(
        &self,
        recipe: &dyn WorkflowRecipe,
        changeset: &Changeset,
    ) -> GoalId;

    /// WorkflowController::new_at, with what the agent's one invocation is given.
    fn agent_orchestration(&self, start: AgentOrchestrationStart) -> AgentOrchestration;
}

/// The arguments of WorkflowController::new_at.
pub struct AgentOrchestrationStart {
    pub fs: Arc<dyn Fs>,
    pub recipe: Arc<dyn WorkflowRecipe>,
    pub graph: Arc<Graph>,
    pub session_dir: Option<PathBuf>,
    pub event_tx: Option<WorkflowEventSender>,
    pub start: GoalId,
}

pub struct AgentOrchestration {
    pub transitions: Arc<dyn TransitionHandler>,
    pub system_prompt: String,
    pub hints: GoalHints,
    /// workflow::get_agent_sink and get_progress_sink, read on the calling thread.
    pub agent_output_sink: Option<AgentOutputSink>,
    pub progress_sink: Option<ProgressSink>,
}

/// The methods of WorkflowEngine, with its signatures.
#[async_trait]
pub trait WorkflowRuns: Send + Sync {
    async fn run_goal(&self, goal: &GoalId, context_values: HashMap<String, Value>)
        -> Result<ExecutionResult, WorkflowRunError>;
    async fn run_full_workflow(&self, context_values: HashMap<String, Value>)
        -> Result<ExecutionResult, WorkflowRunError>;
    async fn run_workflow_from(&self, goal: &GoalId, context_values: HashMap<String, Value>)
        -> Result<ExecutionResult, WorkflowRunError>;
    async fn run_session(&self, session_id: &str) -> Result<ExecutionResult, WorkflowRunError>;
    async fn update_session_context(&self, session_id: &str, updates: HashMap<String, Value>)
        -> Result<(), WorkflowRunError>;
    async fn get_session(&self, session_id: &str) -> Result<Option<Session>, WorkflowRunError>;
}
```

### 2. `tddy-workflow-engine`

- `workflow/recipe.rs` re-exports the two moved items at their present path, as an implementation does with its interface. Its re-export of `GoalHints` and `PermissionHint` stays for the callers behind `tddy-core`.
- New `workflow/orchestration.rs`: the two bodies unchanged, `self` becoming `recipe`.

```rust
pub fn orchestration_system_prompt(recipe: &dyn WorkflowRecipe, current: &GoalId) -> String;
pub fn orchestration_hints(recipe: &dyn WorkflowRecipe, current: &GoalId) -> GoalHints;
```

- `WorkflowEngine` implements `WorkflowRuns` by calling its own methods. New unit struct `RecipeEngines` implements `WorkflowEngines` over the functions named in §1. The thread-local sinks stay where they are.
- Two callers of the moved methods change to the functions, through the `tddy_core::workflow` path they already use: `build_managed_workflow` in `tddy-cli-sessions/src/session_toolcall.rs`, and the test `orchestration_system_prompt_describes_transition_and_subagent_protocol` in `tddy-workflow-recipes/src/tdd/mod.rs`.

### 3. `tddy-log`

```rust
// api/mod.rs
pub trait SessionLogs: Send + Sync {
    /// log_backend::redirect_debug_output
    fn redirect_debug_output(&self, fs: Arc<dyn Fs>, path: &Path);
    /// log_backend::resolve_log_defaults
    fn resolve_log_defaults(
        &self,
        fs: Arc<dyn Fs>,
        conversation_output_path: Option<PathBuf>,
        debug_output_path: Option<&Path>,
        session_dir: &Path,
    ) -> Option<PathBuf>;
}
```

New unit struct `ProcessLog` in `src/` implements it over the two functions. The statics stay in `log_backend.rs`.

### 4. `tddy-agent-skills/start-slash`

`feature_start_slash.rs` moves whole, with its five tests: `DEFAULT_UNSPECIFIED_WORKFLOW_RECIPE_CLI_NAME`, `SHIPPED_WORKFLOW_RECIPE_CLI_NAMES`, `feature_slash_menu_start_command_labels`, `next_session_recipe_cli_name_after_start_slash_structured_workflow_complete`, `parse_feature_start_slash_line`, `remainder_after_start_slash_line`. `tddy-agent-skills` stops exporting them. Every caller names the part:

| Caller | Uses |
|---|---|
| `tddy-agent-skills/src/agent_skills.rs` | `feature_slash_menu_start_command_labels` |
| `tddy-presenter/src/presenter/presenter_impl/workflow_run.rs` | `DEFAULT_UNSPECIFIED_…`, `parse_…`, `remainder_…` |
| `tddy-tui/src/view_state.rs` | `parse_…` |
| `tddy-coder/src/recipe.rs` | `DEFAULT_UNSPECIFIED_…` |
| `tddy-workflow-recipes/src/feature_start_slash.rs` | its present list; `tddy-coder/tests/default_free_prompt_start_slash_acceptance.rs` reads it there |

### 5. `tddy-presenter`: every use of the three targets

The three crates are named only in `src/lib.rs`; the uses below reach them through `crate::`. Its `tests/` use none.

- **Injection.** One value replaces the `fs` parameter of `Presenter::new` and `workflow_runner::run_workflow`, and the `fs` field of `AgentSessionConfig`. It has no default, so a caller that injects nothing does not compile.

```rust
#[derive(Clone)]
pub struct WorkflowHost {
    pub fs: Arc<dyn Fs>,
    pub engines: Arc<dyn WorkflowEngines>,
    pub logs: Arc<dyn SessionLogs>,
}
```

- **P219 `tddy-workflow-engine`**

| Use | Where | Goes to |
|---|---|---|
| `WorkflowRecipe`, `WorkflowEventSender` | `state_groups`, `presenter_impl` and its `wiring`, `agent_session_runner`, `workflow_runner`, the two test recipes | the api |
| `WorkflowEngine::with_fs`, four sites | `workflow_runner` | `WorkflowEngines::engine` |
| `run_goal`, `run_full_workflow`, `run_workflow_from`, `run_session`, `update_session_context`, `get_session` | `workflow_runner` | `WorkflowRuns` |
| `start_goal_for_session_continue` | `workflow_runner` | `WorkflowEngines` |
| `WorkflowController::new_at`, `get_agent_sink`, `get_progress_sink`, `recipe.orchestration_*` | `agent_session_runner` | `WorkflowEngines::agent_orchestration` |
| `workflow::{graph, hooks, context, task}`, `session::workflow_engine_storage_dir` | `workflow_runner`, the two test recipes | `tddy_graph`, which defines them |
| `workflow::ids`, `GoalHints`, `PermissionHint` | several | `tddy_workflow`, which defines them |

- **P590 `tddy-log`**: `redirect_debug_output` (one site) and `resolve_log_defaults` (two), all in `workflow_runner`, go to `SessionLogs`.
- **P215 `tddy-agent-skills`**: the three names in §4.

### 6. Who builds a `Presenter`

Each passes `RecipeEngines` and `ProcessLog`. `tddy-core`'s globs already carry every item of both crates, so no re-export is added.

- `tddy-coder/src/run.rs`, three sites, through `workflow_host(fs) -> WorkflowHost` in a new file `tddy-coder/src/workflow_host.rs`.
- Tests: `tddy-coder/tests/presenter_integration.rs` (3), `tddy-coder/tests/prompt_slash_skills_acceptance.rs`, `tddy-coder-cli/tests/presenter_refine_worktree.rs`, `tddy-service/src/integration_tests.rs` (3), `tddy-tui-testkit/tests/support/mod.rs`, `tddy-livekit-compat-tests/tests/acp_session_livekit.rs` and `examples/rpc_demo.rs`; `run_workflow` in `tddy-integration-tests/tests/workflow_runner_debug_log.rs`.

`tddy-coder` and `tddy-service` are deep modules that name `tddy-core` today (P77, P242). They gain no edge.

### 7. Suites

| Test | To | Why |
|---|---|---|
| `agent_session_drives_workflow_via_transitions_in_one_invoke` and `subagent_provisional_transition_needs_orchestrator_commit` (`agent_session_runner.rs`) | `tddy-presenter/whole/wiring-tests/tests/agent_session_transitions.rs`, with `LinearTestRecipe`, `ScriptedBackend` and their lock | they assert what the real `WorkflowController` commits |

Every assertion is kept. The presenter's other unit tests stay, and their four `Presenter::new` sites take test ports from `test_support.rs`: `SessionLogs` that touches no global, and `WorkflowEngines` whose runs end in an error. One test starts a workflow, `start_slash_restart_unblocks_workflow_waiting_for_first_feature_input`. It asserts only that `handle_intent` returns and never reads the run's result; it gets a backend that answers an empty turn in place of `ScriptedBackend`.

New tests: `RecipeEngines` returns the controller's handler and the same prompt and hints as the functions, and hands on the sinks set on the calling thread; `ProcessLog` resolves the conversation path as the function does.

### 8. Gates

Guard; `-Dwarnings` builds and test-target builds of the three owners with their apis and the new part, `tddy-presenter` and its wiring tests, `tddy-tui`, `tddy-cli-sessions`, `tddy-workflow-recipes`, `tddy-coder`; test-target builds of `tddy-core`, `tddy-service`, `tddy-coder-cli`, `tddy-tui-testkit`, `tddy-integration-tests` and `tddy-livekit-compat-tests`.

## Decisions

- **`WorkflowRecipe` moves to the engine's api, and n37b can follow.** Every type in it is in an interface or a contract. With it there, n37b can give `tddy-workflow-recipes/api` a resolver port returning `Arc<dyn WorkflowRecipe>`. What stays for n37b: the resolver port, its injection at three places in `tddy-agent-launch`, and the suites that start a managed session with a real recipe. Rejected: a home in `tddy-workflow-recipes/api`, because the engine would then depend on the recipes' interface to run them.
- **The two `orchestration_*` methods leave the trait.** They compose a prompt and a permission set, which an api may not do. No recipe overrides either, so a function gives every caller the same text and hints. What is lost is the option to override them, which nothing uses.
- **The other defaults stay in the trait.** They are what a recipe that says nothing means: `false`, `None`, "the start goal", one fixed sentence. Making them required would copy them into seven recipes and three test recipes.
- **The engine is a port with a factory**, because the presenter builds several engines in one run (start goal, refinement, main run), each with its own hooks and storage directory. Rejected: moving the runner loop out of the presenter, which is the presenter's own behaviour.
- **The sinks come back from `agent_orchestration`.** They are thread-locals of the engine, and the presenter reads them on the same thread, before its first `await`. Rejected: dropping the read because no hook sets them on that path today; that would be a behaviour change by argument.
- **The log sink is a port, not a library**: both functions write the process's log state and open files.
- **`/start-<recipe>` is a library part, not an api and not a port.** Parsing is logic, so an api may not hold it; it is pure, so a port would only be an injection to forget.
- **`SHIPPED_WORKFLOW_RECIPE_CLI_NAMES` moves unchanged.** #1605 adds `SUPPORTED_RECIPE_NAMES` with the same seven names to `tddy-workflow-recipes/api`. The two lists exist twice on master already, and a test in `tddy-workflow-recipes` checks that the slash menu offers every supported name. A library may not read an interface, so if they are joined, the api's constant takes the library's. Follow-up, not this PR.
- **No fallback is added.** A missing engine or log sink is a compile error.
- **Contract self-review:** the three deleted files are the three rows of `Rows cut`. A search of `tddy-presenter`, tests included, finds the three crates named only in the `use` lines of `src/lib.rs`; every name those lines bring in is in §4 or §5 with where it goes. No row is its own cascade: the callers that change outside the presenter keep their edges and gain only the library.

## Risks

- `Presenter::new` changes in 14 places outside the crate, in five packages, and `run_workflow` in one more. Each is a compile error until changed. `acp_session_livekit` and `rpc_demo` are `livekit` targets, so a scoped build has to name them.
- `#[async_trait]` needs the engine's futures to be `Send`. They await only `Task` and `SessionStorage`, whose futures are `Send` already; the first build confirms it.
- `tddy-core` gets two more `api` modules through its globs. Its explicit `pub use tddy_changeset::api` keeps `tddy_core::api` what it is.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
