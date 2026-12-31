# flat-t4 n37b: agent launch asks for a workflow recipe through a port (#flat-t4 37b)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch` stops naming `tddy-workflow-recipes`. It resolves the recipe of a managed session through a port that
  the daemon installs once on the session host.
- The supported recipe names are written once. Today two lists carry them, and a comment asks to keep them in sync.
- No behaviour changes in a daemon: the port calls the function that is called today, with the same arguments.

## Rows cut

| Row | From | To |
|---|---|---|
| P36 | `tddy-agent-launch` | `tddy-workflow-recipes` |

P85 (`tddy-coder`) stays with n54f, and P400 (`tddy-workflow-recipes` -> `tddy-core`) with n68.

## How large it is

Counted by grep on `4cf246d3b`:

| What | Files |
|---|---|
| Production files that call the resolver | 3 of `tddy-agent-launch`, one call each |
| Files that build a `DaemonSessionHost` | 142 (one production site: `mount_host.rs`) |
| Of those suites, the ones that reach the resolver | 7 files (list in step 4) |
| Unit test modules that reach it | 1 |

The other hosts start sessions with no recipe, or are refused before the resolver, so they need no line.

**This node needs suites run.** A host without the port compiles, and refuses a managed start at run time. The seven files
prove the change; a compile check does not. Three of them are tagged `host-tools`: CI runs those in
`Rust tests with host tools`, **which is not a required check**, so whoever lands this reads that job. `claude_cli_jail_from_spec_acceptance`
is `seatbelt` only and runs in no CI job: it is compiled, and its one line is reviewed by eye. An implementer who may only compile leaves the runs to CI and says so.

## Boundaries

- Classes touched: `tddy-agent-launch`, `tddy-workflow-recipes`, `tddy-session-lifecycle` (deep modules);
  `//packages/tddy-workflow-recipes/api:api` (interface); `tddy-agent-skills/start-slash` (library); `tddy-daemon` (wiring);
  tests of `tddy-daemon-rpc`; three `whole` parts of `tddy-session-lifecycle` (tests only).
- No new package, no external crate, no new allowlist row.
- New edges: `//packages/tddy-workflow-recipes/api:api` -> `//packages/tddy-workflow-engine/api:api` (interface to interface;
  nothing below the second names the first, so there is no circle). `tddy-session-lifecycle` and `tddy-daemon-rpc` ->
  `tddy-agent-skills/start-slash` (library). The three `whole` parts -> `tddy-workflow-recipes`.
- The first of these edges has a cost: `tddy-session-files`, `tddy-demo-vm-service` and `tddy-tools`, which use the recipes'
  api, are now also built again when the api of the workflow engine changes.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- Size (`lines.py`, production / tests): `tddy-agent-launch` 36,255 / 20,762 and `tddy-session-lifecycle` 20,428 / 39,605, both
  over the limit. They gain about 15 and 25 production lines of injection. `tddy-session-lifecycle` loses about 400 lines of tests
  to its `whole/wiring-tests` (3,742) and gains a fixture of about 110. `tddy-workflow-recipes` 8,747 / 4,920, its api 118.
  Splitting the large ones is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 37b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/agent-launch-recipes`
**Why standalone:** its needs (#1605, #1609) are on `master`.

## Dependencies

It needs no open PR. Land it after **#1641, #1652 and #1651**, because its edits in the shared files are one or two lines each and
theirs are not. Files expected to overlap (for #1641, #1642 and #1651, which hold only their plans today, read from their
changesets):

| PR | Files |
|---|---|
| #1651 (n43) | `cli_agent_steps/resumed_wiring.rs`, `svc_resume_sandboxed_cli_harness_session.rs`, `placement.rs`: **the same three calls**, where `GitCli` becomes its injected git. Also `launch_ports.rs`, `cli_branch_starts.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`, and the suites that start a session |
| #1652 (n34) | `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`, `tests/agent_registry_support/mod.rs`, `BUILD.bazel` of `tddy-session-lifecycle`, its `whole/wiring-tests` and `whole/tools-cli-tests`, and of `tddy-daemon-rpc` |
| #1641 (n70) | `launch_ports.rs`, `handler_state.rs`, `mount_host.rs`, `whole/wiring-tests` |
| #1642 (n70b) | `svc_host_groups.rs`, `tests/project_home_support/mod.rs` |
| n53 (P18, P137) | `launch_ports.rs`, `cli_branch_starts.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`, `test_util.rs`, `tests/agent_registry_support/mod.rs`. Do not run it beside this node |

P36 does not wait for P16: the calls pass `Arc::new(tddy_git::GitCli)` until #1651 changes that argument.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P36.json` is deleted. `guard_test` then fails on exactly that edge.
- No stubs are pushed.

## Green wave

After #1651. One lane.

## Plan

### 1. The port, in `packages/tddy-workflow-recipes/api/recipe_resolver.rs`

```rust
/// The workflow recipes, by name.
pub trait WorkflowRecipes: Send + Sync {
    /// The recipe `recipe_name` names. `Err` is the unknown-recipe message.
    fn recipe_of(
        &self,
        git: &GitProgram,
        plumbing: Arc<dyn GitPlumbing>,
        recipe_name: &str,
        fs: Arc<dyn Fs>,
    ) -> Result<Arc<dyn WorkflowRecipe>, String>;
}
```

- `WorkflowRecipe` is `tddy_workflow_engine_api::api::recipe::WorkflowRecipe`, the type `tddy_core::workflow::recipe` names too.
- Arguments and error are those of `SessionArtifactManifests::manifest_of`, beside it.
- `recipe_resolve.rs`: `RecipeManifests` implements it with one call of `resolve_workflow_recipe_from_cli_name`. The function
  stays for `tddy-coder` (P85).

### 2. Injection

| Where | Becomes |
|---|---|
| `svc_host_groups.rs` (`HostPorts`) | `workflow_recipes: Option<Arc<dyn WorkflowRecipes>>`, `None` in `unwired()` |
| `svc_artifact_manifest_wiring.rs` | `DaemonSessionHost::with_workflow_recipes(..)`, in the form of `with_artifact_manifests` |
| `handler_state.rs` (`launch_sessions()`) | passes it on |
| `launch_ports.rs` (`LaunchSessions`) | `pub workflow_recipes: Option<Arc<dyn WorkflowRecipes>>` and `fn workflow_recipes(&self) -> Result<Arc<dyn WorkflowRecipes>, Status>` |
| `tddy-daemon/src/runtime/mount_host.rs` | `.with_workflow_recipes(Arc::new(tddy_workflow_recipes::recipe_resolve::RecipeManifests))` |

**Without it, a start or resume that names a recipe is refused by name**: `FAILED_PRECONDITION`, "this session host was given no
workflow recipes". A session with no recipe never asks. Nothing falls back to a default.

### 3. Callers in `tddy-agent-launch`

| File | Today | Becomes |
|---|---|---|
| `placement.rs` (204) | `managed_recipe_for(git, fs, req)` | a method of `LaunchSessions`, `managed_recipe_for(&self, req)`: it reads `git_program()`, the port and `fs`. The port is asked for only inside the branch that has a recipe |
| `cli_branch_starts.rs` (50, 291), `svc_start_sandboxed_cli_harness_session.rs` (118) | call it with `&self.git_program()?, &self.fs` | `self.managed_recipe_for(req)?` |
| `svc_resume_sandboxed_cli_harness_session.rs` (72, 139) | `recorded_managed_recipe(git, fs, metadata)` | stays a function, because its unit test calls it: takes `recipes: impl FnOnce() -> Result<Arc<dyn WorkflowRecipes>, Status>`, called after the filter on the recorded name |
| `cli_agent_steps/resumed_wiring.rs` (99) | the resolver | `self.workflow_recipes()?.recipe_of(..)` |

Today `managed_recipe_for` resolves the git program before it looks at the request, so a host without git refuses a start with
no recipe too. The method keeps that order.

### 4. Suites that reach the resolver

| Suite | What it needs |
|---|---|
| `tests/managed_codebase_workflow_acceptance.rs` (5 tests) | **Moves** to `whole/wiring-tests` with `RecipeManifests`: it asserts the start goal of the real `tdd` and the refusal of an unknown name |
| `whole/jail-tests/tests/claude_cli_jail_from_spec_acceptance.rs` (1 of 9; `seatbelt`) | `RecipeManifests`, in `claude_jail_support` |
| `whole/tools-cli-tests/tests/cli_spec_features_acceptance.rs` (1 of 9; `host-tools`) | `RecipeManifests`: it reads the goal in the answer of a real submit |
| `tests/yaml_only_agent_acceptance.rs` (3 of 19; `host-tools`) | the fixture below, from `agent_registry_support` |
| `tests/claude_cli_tmux_reattach_acceptance.rs` (17; `host-tools`) | the fixture |
| `tests/antigravity_managed_acceptance.rs` (1) | the fixture |
| `tests/ensure_project_home_session_replace_edges.rs` (1 of 8) | `NoKnownRecipes` from `project_home_support`: an unknown name is refused with `INVALID_ARGUMENT` |
| `svc_resume_sandboxed_cli_harness_session.rs`, `legacy_stack_recipe_tests` | a double in the module that knows no recipe and names it in its error. The names the real resolver refuses are asserted in `recipe_resolve.rs`: `/green` adds `pr-stack`, `plan-pr-stack` and `orchestrate-pr-stack` there |

- Fixture: `tests/support/one_goal_recipe.rs`, a `WorkflowRecipe` named after what it was asked for, with a graph of one goal, and
  `OneGoalRecipes`, the port over it. The shape is that of `EmptyPresenterTestRecipe`. It is a file of the tests: `test_util` is
  production code and gets no recipe. `NoKnownRecipes`, already there, also implements the new port.
- `ARegistryDaemon`'s builder installs the fixture and takes another source, which `cli_spec_features_acceptance` gives it.
- New tests: a managed start, and a resume of a managed session, on a host with no recipes are refused by name, and no
  agent is started; every supported name resolves through the port to a recipe of that name.

### 5. One list of names

- `api/recipe_names.rs` goes. Its list equals `tddy_agent_skills_start_slash::SHIPPED_WORKFLOW_RECIPE_CLI_NAMES`, order included, and the
  library's is the one that stays, because a library may not name an interface.
- Callers: `approval_policy.rs`, the test in `recipe_resolve.rs`, `svc_list_exec_tools_wiring.rs` (35) and
  `tddy-daemon-rpc/tests/start_session_tool_acceptance.rs` (129). The "keep in sync" comment in `start-slash/src/lib.rs` goes.
- Six files edited and one deleted. A commit of its own.

### 6. Manifests and docs

- `BUILD.bazel`: `tddy-agent-launch` has the api in place of the crate; `tddy-daemon-rpc` and its `whole/worktree-tests` name no recipes api any
  more; the edges of _Boundaries_. `Cargo.toml` of a crate that only names an api keeps the crate with a comment, as elsewhere.
- `bazel/acceptance/*.txt`: the label of the moved suite, in seven lists. `docs/test-suites.md` of `tddy-session-lifecycle`.
- For `/green`: `//tools/flat-dependencies:all`; the units of `tddy-workflow-recipes`, its api, `start-slash` and `tddy-agent-launch`; the seven
  suites; every test target of `tddy-session-lifecycle` and `tddy-daemon` built.

## Decisions

- **A port of its own, not a method on `SessionArtifactManifests`.** About 35 files already install `NoKnownRecipes` there for listings.
  With one port, a managed start on such a host would say "unknown recipe" where the truth is that nothing was wired.
- **The api names the workflow engine's api.** The alternative is a new interface crate with one trait. The type is the point of
  the port, and both are interfaces. The cost is stated in _Boundaries_.
- **`Option` and a refusal, not a constructor argument.** The form of #1605 and #1635.
- **One suite moves, three get a fixture.** What the three assert is a tmux reattach, an overlay and an agent's hooks. Any recipe serves.
- **The list of names is included**, because it is small: a few lines in six files, and a deleted one.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one file, and `guard_test` fails on that edge alone. Each of the three uses that a grep of
  `tddy_workflow_recipes` finds in `tddy-agent-launch` has a line in step 3; its suites have none. Not proven until `/green` runs them:
  that no eighth suite reaches the resolver. The list comes from a grep for a request or a record that names a recipe.

## TODO

- [ ] Rebase onto `master` after #1651; repeat the greps of steps 3 and 4.
- [ ] Port, implementation, host injection.
- [ ] The three callers; fixture; suites; refusal tests.
- [ ] One list of names, as its own commit.
- [ ] Manifests, acceptance labels, docs; guard green with the row gone; `Rust tests with host tools` read on CI.
