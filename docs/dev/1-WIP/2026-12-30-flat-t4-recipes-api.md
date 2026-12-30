# flat-t4 RA: workflow recipes behind an api (#flat-t4 37)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- New `tddy-workflow-recipes/api`: the supported recipe names, the artifact manifest and a port that finds one by recipe name, a port for the goal schemas, and the demo plan with a port that reads it.
- `tddy-demo-vm-service`, `tddy-session-files`, `tddy-session-lifecycle`, `tddy-tools` and the tests of `tddy-daemon-rpc` use only that api. The recipes themselves stay in `tddy-workflow-recipes`; `tddy-daemon` and `tddy-tools-cli` pass the implementations in.

## Rows cut

P170 `tddy-demo-vm-service` -> `tddy-workflow-recipes`, P277 `tddy-session-files` -> `tddy-workflow-recipes`, P315 `tddy-session-lifecycle` -> `tddy-workflow-recipes`, P384 `tddy-tools` -> `tddy-workflow-recipes`, T13 `tddy-daemon-rpc` -> `tddy-workflow-recipes`.

Left out: **P36** `tddy-agent-launch` -> `tddy-workflow-recipes` (see Decisions).

## Boundaries

- Classes: `tddy-workflow-recipes` and the five callers are deep modules; `tddy-daemon` and `tddy-tools-cli` are wiring; `tddy-workflow-recipes/whole/wiring-tests` and `tddy-session-files/whole/wiring-tests` are wiring (tests only). No class changes and no new package: an `:api` is a target.
- New edges. None goes from a deep module to the implementation of another, and no allowlist row is added.
  - `tddy-workflow-recipes/api` -> `tddy-fs/contract`, `tddy-session-store/api` (`WorkflowError`)
  - the five callers -> `tddy-workflow-recipes/api` (for `tddy-daemon-rpc`, tests only)
  - wiring: `tddy-daemon` and `tddy-session-files/whole/wiring-tests` -> `tddy-workflow-recipes`; `tddy-workflow-recipes/whole/wiring-tests` -> `tddy-cli-sessions`, `tddy-stdio`
- Edges that go: `tddy-session-files/api` -> `tddy-git-exec/contract` and `tddy-git/api`; `tddy-demo-vm-service` -> `tddy-fs/contract`.
- No new external crate. The api names `serde` only.
- Size (`lines.py`, production / tests): `tddy-workflow-recipes` 8,779 / 4,889, of which about 150 lines move to its api; `tddy-session-files` 4,560 / 1,893; `tddy-demo-vm-service` 270 / 0; `tddy-tools` 7,155 / 8,178. Treatment: none. `tddy-session-lifecycle` (19,735 / 48,765), `tddy-daemon-rpc` (25,566 / 46,771), `tddy-daemon` (6,810 / 17,938), `tddy-session-activity` (11,214 / 15,864) and `tddy-agent-launch` (35,978 / 20,984) are over the limit already. The first loses two suites; the others change by a few lines. Their splits are separate planned work.
- Out of scope: P85 (n54), T28 (n51), P400 (n68), and every use by wiring crates, which keep the crate's current paths.

## Placement

**Streak:** `#flat-t4` — node 37
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/recipes-api`
**Why standalone:** it needs no open node.

## Dependencies

Nothing must land first. Open PRs that touch the same files; whoever lands second merges:

| Node | Overlap |
|---|---|
| #1592 (n27) | `tddy-tools-cli/src/main.rs`, `mount_host.rs`, the manifests of `tddy-daemon-rpc` and `tddy-session-lifecycle` |
| #1593 (n28) | `mount_host.rs`, `handler_state.rs` |
| #1602 (n59) | plans import changes in `tddy-session-activity/src/session_list_enrichment.rs`, where this node changes one call |

Needed by: n68.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the five row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n68, and n37b below

## Plan

### 1. `tddy-workflow-recipes/api`

Built as the guide says: `has_api = True`, `pub use tddy_workflow_recipes_api::api;` in `src/lib.rs`.

- `recipe_names.rs`

```rust
/// The value of `supported_workflow_recipe_cli_names()`: "tdd", "bugfix", "free-prompting", "grill-me", "tdd-small", "review", "merge-pr".
pub const SUPPORTED_RECIPE_NAMES: &[&str];
```

- `artifact_manifest.rs`: `SessionArtifactManifest`, moved whole (`known_artifacts`, `default_artifacts`, `primary_document_basename`, `context_header_filenames`, `artifact_doc_descriptions`), and

```rust
pub const EXPLORATION_BASENAME: &str = "exploration.md";

pub enum ManifestLookupError {
    /// No recipe has this name; the text of `unknown_workflow_recipe_error`.
    UnknownRecipe(String),
    /// The recipes cannot be asked: none installed on this host, or its git does not resolve.
    Unavailable(String),
}

pub trait SessionArtifactManifests: Send + Sync {
    fn manifest_of(&self, recipe_name: &str) -> Result<Arc<dyn SessionArtifactManifest>, ManifestLookupError>;
}
```

- `goal_schemas.rs`: `SchemaError { instance_path, schema_path, message: String }` and `SchemaManifestError::Parse(String)`, moved whole, and

```rust
pub trait GoalSchemas: Send + Sync {
    /// schema::get_schema
    fn schema(&self, goal: &str) -> Option<&'static str>;
    /// schema::validate_output
    fn validate_output(&self, goal: &str, json_str: &str) -> Result<(), Vec<SchemaError>>;
    /// schema::validation_error_tip
    fn validation_error_tip(&self, goal: &str) -> String;
    /// schema::write_schema_to_path_on
    fn write_schema_to_path(&self, fs: &dyn Fs, goal: &str, out_path: &Path) -> std::io::Result<()>;
    /// schema_manifest::list_registered_goals
    fn registered_goals(&self) -> Result<Vec<String>, SchemaManifestError>;
}
```

- `demo_plan.rs`: `DemoPlan`, `DemoStep`, `DemoMode`, `PortMap`, moved whole with their serde attributes, and

```rust
pub trait DemoPlans: Send + Sync {
    /// writer::read_demo_plan_file_on
    fn read(&self, session_dir: &Path) -> Result<DemoPlan, WorkflowError>;
}
```

### 2. `tddy-workflow-recipes`

- The modules the types leave (`session_artifact_manifest`, `parser::planning`, `schema`, `schema_manifest`, `writer`) re-export them at their present paths, for the crate's own code and its wiring callers. `supported_workflow_recipe_cli_names()` stays and returns the constant.
- Three adapters, each calling the functions named above:
  - `EmbeddedGoalSchemas`, a unit struct over `schema` and `schema_manifest`.
  - `SessionDemoPlans { fs: Arc<dyn Fs> }`.
  - `RecipeManifests { git: GitResolver, plumbing: Arc<dyn GitPlumbing>, fs: Arc<dyn Fs> }` over `workflow_recipe_and_manifest_from_cli_name`. A git that does not resolve is `Unavailable`.

### 3. Callers: every use of the target

- **P170 `tddy-demo-vm-service`**, one use: `read_demo_plan_file_on` in `demo_vm_coordinate_handlers.rs`.
  - `DemoVmState` gets `demo_plans: Option<Arc<dyn DemoPlans>>` in place of `fs`, which nothing else reads. Without it `StartDemoVm` answers `FAILED_PRECONDITION`, as it does without a VM backend.
  - `DaemonSessionHost::with_demo_vm(vm, demo_plans)` installs both: `svc_demo_vm_ports.rs`, `svc_host_groups.rs`, `handler_state.rs`. Its one caller is `tddy-daemon/src/runtime/mount_host.rs`.
- **P277 `tddy-session-files`**, three uses.
  - `EXPLORATION_BASENAME` in `stack_doc_attachments.rs`: from the api.
  - `SessionArtifactManifest` and `workflow_recipe_and_manifest_from_cli_name` in `session_context_docs.rs`: `SessionContextDocsOn::new(manifests, fs)`; `context_docs_for_session_on` and `read_session_context_doc_utf8_on` take `manifests: &dyn SessionArtifactManifests` in place of `git` and `plumbing`, which only the resolver used.
  - `SessionContextDocs::context_docs_for_session` returns `Result<Vec<ContextDoc>, Status>`. A blank or unknown recipe still lists the attachments alone; `Unavailable` is an error.
  - `LaunchSessionFiles::context_docs(&self, fs)` loses `git` and `plumbing`. `HostSessionFiles` gets `manifests: Arc<dyn SessionArtifactManifests>`. `NoArtifactManifests`, in `session_context_docs.rs`, answers `Unavailable` and is what an unwired host holds.
  - Followers: `session_list_enrichment.rs` in `tddy-session-activity` (propagates the error, sets `entry.recipe` before it asks, and its fake `NoContextDocs` returns `Ok`); both calls in `tddy-agent-launch/src/session_list_feed_ports.rs`, whose `OwnSessionLister` loses `git`.
  - The host gets `with_artifact_manifests(Arc<dyn SessionArtifactManifests>)`, called in `mount_host.rs` with `RecipeManifests`.
- **P315 `tddy-session-lifecycle`**: `supported_workflow_recipe_cli_names` in `svc_list_exec_tools_wiring.rs` becomes `SUPPORTED_RECIPE_NAMES`. `resolve_workflow_recipe_from_cli_name` in two suites: they move (§4).
- **P384 `tddy-tools`**
  - `cli.rs`: `run_submit` and `run_get_schema` take `schemas: &dyn GoalSchemas` after `fs`; `output_validation_error_with_tip` names the api's `SchemaError`.
  - `cli/changeset_commands.rs`: `run_list_schemas(schemas, args)`, `run_persist_changeset_workflow(fs, schemas, args)`.
  - The four calls are in `tddy-tools-cli/src/main.rs`, which passes `&EmbeddedGoalSchemas`. The `tddy_workflow_recipes::github_pr` strings in `github_pr.rs` are log targets and stay.
  - `validate_output` in one suite: it moves (§4).
- **T13 `tddy-daemon-rpc`**, one use: `supported_workflow_recipe_cli_names` in `tests/start_session_tool_acceptance.rs` becomes the constant.
- Manifests: the callers' `BUILD.bazel` name `//packages/tddy-workflow-recipes/api`. Their `Cargo.toml` entries stay, because an api has no Cargo package. `tddy-daemon` gains the entry.

### 4. Suites

| Suite | To | Why |
|---|---|---|
| `tddy-session-lifecycle/tests/managed_workflow_transition.rs` | `tddy-workflow-recipes/whole/wiring-tests` | runs the real `tdd` recipe; names `tddy_cli_sessions::session_toolcall`, the owner of what it drives |
| `tddy-session-lifecycle/tests/managed_workflow_github_token.rs` | the same | the same |
| `tddy-tools/tests/persist_changeset_github_tools_acceptance.rs` | `tddy-workflow-recipes/tests` | tests only the recipes' schema |

Every assertion is kept. Two suites stay and get a fake `SessionArtifactManifests` that knows one recipe, `bugfix`, with `fix-plan.md` and `exploration.md`: the unit tests of `session_context_docs.rs` and `tests/pr_stack_context_docs_acceptance.rs`. `session_list_context_docs_acceptance` in the wiring tests keeps the real recipes, through `RecipeManifests`.

New tests: `StartDemoVm` without a demo-plan reader is refused; a listing on a host without manifests is an error for a named recipe and lists the attachments for a blank one; each name in `SUPPORTED_RECIPE_NAMES` resolves through `RecipeManifests`.

### 5. Gates

Guard; `-Dwarnings` builds and test-target builds of `tddy-workflow-recipes`, its api and wiring tests, `tddy-demo-vm-service`, `tddy-session-files` and its wiring tests, `tddy-tools` and `tddy-tools-cli`; builds of `tddy-session-activity`, `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc` and `tddy-daemon`, about 10 targets a batch.

## Decisions

- **P36 is left out; follow-up node n37b (needs n37 and n56).** `tddy-agent-launch` resolves a recipe in three places (`placement.rs`, `svc_resume_sandboxed_cli_harness_session.rs`, `cli_agent_steps/resumed_wiring.rs`) and runs what it gets, so its port has to return `Arc<dyn WorkflowRecipe>`. That trait is in `tddy-workflow-engine/src`, and n56 gives it an api; an interface may not name an implementation. The trait's default methods also compose the orchestrator's prompt and hints, which n56 has to place first. In addition, the `tddy-session-lifecycle` suites that start a managed session with a real recipe would have to move to wiring tests (`managed_codebase_workflow_acceptance`, `antigravity_managed_acceptance` and others to be listed then). Rejected: moving the trait here, which takes n56's main decision in passing.
- **The recipe names are a constant in the api.** They are the accepted values of a protocol field (`StartSession.recipe`), which the guide allows there. The table from name to recipe stays in the implementation, and a test holds the two together. Rejected: a port method, which every host in the tests of `tddy-daemon-rpc` would need only to list its tools.
- **The schemas are a port, not a library.** Validating is pure, but the module also caches parsed schemas in a static and writes files, and the embedded `generated/` directory belongs to the recipes' generator.
- **A missing manifest source is an error, not an empty list.** The listing already logs an enrichment error and keeps the row, so an unwired host shows the session without documents and logs why. Today's behaviour for blank and unknown recipes does not change.
- **One behaviour change:** listing sessions no longer fails when the host's git does not resolve, because only the recipe lookup needed it. The affected rows then lose their documents, with the logged error.
- **The two managed-workflow suites go to the recipes' existing wiring tests**, not to a new package below `tddy-session-lifecycle`: they join `tddy-cli-sessions` with a real recipe and use nothing of the session host.
- **Re-exports stay inside `tddy-workflow-recipes`**, as in every crate with an api. No caller that loses its edge uses them, and `tddy-core` gains none.
- **Contract self-review:** the five deleted files are the five rows of `Rows cut`. Every `tddy_workflow_recipes::` use in the five crates, tests included, is listed in §3 with where it goes: a value of the api, a port, or a suite that moves. Nothing else in them names the crate except log targets and comments.

## Risks

- `mount_host.rs` and `handler_state.rs` are edited by most open nodes; expect a merge.
- `SessionContextDocs` changes its return type across four crates, so those have to be built together.

## TODO

- [x] Create changeset (this file)
- [ ] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
