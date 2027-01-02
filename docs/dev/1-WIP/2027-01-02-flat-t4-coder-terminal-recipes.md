# flat-t4 n54d + n54f: a coder run is handed its terminal service and its workflow recipes (#flat-t4 54d)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- The binary builds `terminal_session.TerminalSessionService` for the coder's participant. The coder says which terminals it
  runs, who drives them and what it refuses.
- The binary hands the coder its workflow recipes, and what reads the two goal reports the plain CLI prints.
- `tddy-coder` stops naming `tddy-terminal-rpc` and `tddy-workflow-recipes`, its tests included. It keeps their `api/`.
- A run behaves as before: the same RPC answers, refusal texts, log lines and printed lines.

## Rows cut

| Row | From | To |
|---|---|---|
| P82 | `tddy-coder` | `tddy-terminal-rpc` |
| P85 | `tddy-coder` | `tddy-workflow-recipes` |

Left: `P76` (coding-agent specs, n54e), `P77` (core, n54h, last), and `T37` (the spawning change).

## Every use, on `4a5a577db`

P82, under `packages/tddy-coder/src/session_participant`:

| Place | Use | After |
|---|---|---|
| `terminal_manager.rs:27` | `api::MAIN_TERMINAL_ID` | path: `tddy_terminal_rpc_api::api` |
| `terminal_session_adapter.rs` | `api::{TerminalSession, TerminalSessionStore}` | path, as above |
| `terminal_session_service.rs` | `api::TerminalControl`, `ControlChange`, `ControlClaim` (all in the api today) | path, as above |
| the same file | `TerminalKind`, `TerminalLaunch`, `TerminalDescriptor`, `TerminalRoster` | § 1, values of the coder |
| the same file | `build_terminal_session_entry`, `TerminalSessionPorts`, `NoRecordedHistory`, `NoMainReattach`, `NoTmux`, `DEFAULT_INITIAL_FRAME_BYTES` | § 1, in `tddy-coder-cli` |
| `connection_service_participant/tests.rs:130` | the generated messages, in six tests | the tests move (M1) |

P85, under `packages/tddy-coder`:

| Place | Use | After |
|---|---|---|
| `src/recipe.rs` | `WorktreeSetupFactory`, `resolve_workflow_recipe_from_cli_name` (also re-exported) | § 2, the `WorkflowRecipes` port that exists |
| `src/run.rs:24`, `:3683`, `:3688` | `parse_refactor_response`, `parse_evaluate_response` | § 2, the new `GoalReports` port |
| `src/remote.rs:128` | `permissions::build_remote_allowlist`, re-exported | the function moves here (M2) |
| `src/run.rs:4578` | `BugfixRecipe`, `TddRecipe`, in seven tests | the tests move (M3) |
| `tests/default_free_prompt_start_slash_acceptance.rs` | four functions that `tddy-agent-skills/start-slash` defines or backs | path; see § 3 |
| `tests/presenter_integration.rs`, `tests/prompt_slash_skills_acceptance.rs` | the real recipes | the suites move (M4, M5) |

Nobody outside `tddy-coder` uses `tddy_coder::resolve_workflow_recipe_from_cli_name` or the recipes crate's
`build_remote_allowlist`.

## Boundaries

- No RPC, message, file on disk, flag or text changes.
- `tddy-terminal-rpc` does not change at all. Its port traits stay where they are: `P312` moves them, with a contract part
  for `terminal_session.proto`.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, and the specs code in `tddy-coder` (`P76`).
- `tddy-coder/src/run.rs` stays over its line budget. It loses seven tests and no production code.

Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Before | After, about |
|---|---|---|
| `tddy-coder` | 6,664 / 8,395 | 6,680 / 6,600 |
| `tddy-coder-cli` | 549 / 3,734 | 640 / 5,400 |
| `tddy-workflow-recipes` | 8,991 / 4,319 | 9,000 / 4,330 |
| `tddy-workflow-recipes/whole/wiring-tests` | 0 / 1,705 | 0 / 1,860 |

`tddy-workflow-recipes` is at the 9,000-line mark: `build_remote_allowlist` leaves and the port's implementation comes.
What moves when the next feature comes: `parser`, which is a codec, as a library part.

## Placement

**Streak:** `#flat-t4`, nodes 54d and 54f
**Unit:** standalone, one PR for both rows
**Base:** `master`
**Branch:** `feature/flat-t4/coder-terminal-recipes`

## Dependencies

**None. It can be built at once, in any order with the other open PRs.**

| PR | Overlap |
|---|---|
| #1717 (n84a) | One line of `tddy-coder/src/run.rs` (`:191`, the path of `LaunchKind`). No line of this plan is near it |
| #1686, #1687, #1715, #1718, #1719, #1720, #1724 | No shared source found in their plans or built lanes; `Cargo.lock` at most |

Later: n54e (`P76`) edits `run.rs`, `RunEngines` and `engines.rs` too, so it is planned after this lands.

## Green wave

One builder. P82 first, then P85: each leaves the tree building.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P82.json` and `P85.json` are deleted.
- [x] `//tools/flat-dependencies:all` with the two files deleted: `guard_test` fails on exactly these two edges (1 of its 65 tests); the
  other three targets pass.
- No stubs are pushed.

## Plan

### 1. The terminal service (`P82`)

`RpcSurfaces` (`tddy-coder/src/rpc_surfaces.rs`) gains one method, beside `session`:

```rust
/// The `terminal_session.TerminalSessionService` of the session's participant.
fn terminals(&self, session: SessionTerminals) -> ServiceEntry;
```

New in `session_participant/terminal_session_service.rs`, all plain values of the coder:

```rust
/// Maps one name to another, or to nobody.
pub type NameResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// What the coder answers for its terminals; the handlers are the binary's.
pub struct SessionTerminals {
    /// A session token to the identity it is served as.
    pub identities: NameResolver,
    /// That identity to the OS user its terminals run as.
    pub os_users: NameResolver,
    pub terminals: Arc<dyn TerminalSessionStore>,
    pub control: Arc<dyn TerminalControl>,
    pub roster: Arc<CoderTerminalRoster>,
}

/// What a start asks this participant to run. It runs the login shell only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskedTerminal<'a> {
    LoginShell,
    Agent(&'a str),
    Tmux,
    SandboxedShell,
    SandboxedAgent(&'a str),
    TargetShell,
    TargetAgent(&'a str),
    TargetTmux,
}

/// One running shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningShell {
    pub terminal_id: String,
    pub kind: String,
    pub pid: u32,
}

impl CoderTerminalRoster {
    pub fn new(svc: Arc<SessionConnectionService>) -> Self;              // as today
    pub async fn start(&self, session_id: &str, asked: AskedTerminal<'_>, login_shell: &str) -> Result<String, Status>;
    pub async fn stop(&self, terminal_id: &str) -> bool;
    pub async fn list(&self) -> Vec<RunningShell>;
}
```

The three methods are the bodies of today's `impl TerminalRoster`, with the refusals word for word. `{agent:?}` prints a `&str`
as it prints the `String` today. The check of the session id stays first.

Changed signatures:

```rust
pub fn coder_terminal_session_entry(svc: Arc<SessionConnectionService>, surfaces: &dyn RpcSurfaces) -> ServiceEntry
pub fn session_service_entries(svc: SessionConnectionService, surfaces: &dyn RpcSurfaces) -> Vec<ServiceEntry>
fn session_service_entries_from(svc: Arc<SessionConnectionService>, surfaces: &dyn RpcSurfaces) -> Vec<ServiceEntry>
```

`coder_terminal_session_entry` calls `surfaces.terminals(..)` and wraps the answer in `CoderTerminalSessionRpc` as today, so
`WatchTerminalControl` is still refused by the coder. `os_users` stays a closure over `current_os_user()`: it is read on
every request.

New in `tddy-coder-cli`: `src/session_terminals.rs`, a mapping without decisions:

```rust
/// The coder's roster as the terminal service reads it.
pub struct ServedRoster(pub Arc<CoderTerminalRoster>);   // impl tddy_terminal_rpc::TerminalRoster

/// `terminal_session.TerminalSessionService` over `session`.
pub fn terminal_entry(session: SessionTerminals) -> ServiceEntry
```

- `ServedRoster::start` maps `TerminalKind` to `AskedTerminal` in one exhaustive `match`: `Agent` and `TmuxWrappedAgent` to
  `Agent`; `Tmux` and `TmuxNew` to `Tmux`; `TargetTmux`, `TargetTmuxNew` and `TargetTmuxAgent` to `TargetTmux`; the others
  one to one. `list` adds `tmux_session: None`. `stop_as` and `launch_chains` keep the trait's defaults, as today.
- `terminal_entry` fills `TerminalSessionPorts` with `NoRecordedHistory`, `NoMainReattach`, `NoTmux` and
  `DEFAULT_INITIAL_FRAME_BYTES`, as `coder_terminal_session_entry` does today.
- `ServiceSurfaces::terminals` calls it.

Callers of the changed signatures:

| Place | Passes |
|---|---|
| `src/run.rs:1998`, `:3358` | `&*surfaces`, already in scope |
| `session_participant/mod.rs:117` (`spawn_session_participant_with`) | `&*opts.surfaces` |
| `session_participant/activity_service.rs:562` (a unit test) | a `#[cfg(test)]` double of `RpcSurfaces` in `mod.rs`, beside `UnusedPtySpawner`, whose entry serves nothing |
| `tests/participant_host_port.rs` (`SessionEntriesOnly`) | implements `terminals` in the same way |
| `tddy-coder-cli/tests/session_participant_engines_acceptance.rs:124`, `two_server_parity_acceptance.rs:517`, `:948`, `:1046` | `&ServiceSurfaces::new(..)` |
| `two_server_parity_acceptance.rs:537` | `ServedRoster(Arc::new(CoderTerminalRoster::new(svc)))` |

`tddy-livekit-compat-tests` hands `ServiceSurfaces` in already and does not change.

### 2. The recipes (`P85`)

`RunGit` swaps one field for two. Its name and every signature that takes it stay:

```rust
pub struct RunGit {
    pub program: GitProgram,
    pub plumbing: Arc<dyn GitPlumbing>,
    /// The recipes its workflows are chosen from.
    pub recipes: Arc<dyn WorkflowRecipes>,      // tddy_workflow_recipes_api::api::recipe_resolver, exists
    /// What reads the goal reports the plain CLI prints.
    pub reports: Arc<dyn GoalReports>,
}
```

`disk_recipe` becomes `git.recipes.recipe_of(&git.program, git.plumbing.clone(), name.trim(), fs.clone())`. The adapter,
`RecipeManifests { worktrees }`, exists and does what `disk_recipe` does today: it builds the worktree set-up, then resolves
the name. The unknown-recipe text is the same function's.

New in `tddy-workflow-recipes/api/goal_reports.rs`:

```rust
/// What a refactor goal reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefactorReport {
    pub summary: String,
    pub tasks_completed: u32,
    pub tests_passing: bool,
}

/// Reads what the goals of a workflow reported.
pub trait GoalReports: Send + Sync {
    /// The report in a refactor goal's `output`. `None`: it holds none.
    fn refactor_report(&self, output: &str) -> Option<RefactorReport>;
    /// The summary in an evaluation report. `None`: it holds none.
    fn evaluation_summary(&self, report: &str) -> Option<String>;
}
```

`ParsedGoalReports`, a unit struct in `tddy-workflow-recipes/src/goal_reports.rs`, implements it over the two parsers.
`run.rs:3683-3695` keeps its order: nothing is printed unless the refactor output parses, and `evaluation-report.md` is read
only then. Both parse errors are dropped today, so `Option` loses nothing.

New in `tddy-coder-cli/src/engines.rs`, for `tddy-coder` and `tddy-demo`:

```rust
/// The git and the recipes a run of this binary works with, over the resolved `program`.
pub fn wire_git(program: tddy_git_exec::GitProgram) -> RunGit
```

It builds `GitCli`, `RecipeManifests { worktrees: tddy_core::git_session_worktree_setup }` and `ParsedGoalReports`. Both
`main.rs` call it, so `tddy-demo` drops its own edge to `tddy-git`.

`tddy_coder::resolve_workflow_recipe_from_cli_name` is dropped from `recipe.rs` and `lib.rs`; no re-export replaces it.

### Moves

Each works with the restructure engine or by hand. By hand: recorded under _Decisions_ as "hand move (operator, 2027-01-02)".

| # | What | From | To | Tests |
|---|---|---|---|---|
| M1 | six tests: `start_terminal_session_refuses_a_request_naming_another_session`, `..._refuses_an_agent_kind`, `..._refuses_a_tmux_kind`, `list_tmux_sessions_is_refused_by_a_tool_session`, `stop_terminal_session_rejects_the_main_terminal`, `stream_terminal_output_is_server_streaming`, and the constant `ANOTHER_SID` | `tddy-coder/src/session_participant/connection_service_participant/tests.rs` | `tddy-coder-cli/tests/session_participant_engines_acceptance.rs`, which has the same five helpers | 6 |
| M2 | fn `build_remote_allowlist` and its unit test | `tddy-workflow-recipes/src/permissions.rs:146-155`, `:194-211` | `tddy-coder/src/remote.rs` | 1 |
| M3 | module `start_goal_for_session_continue_contract_tests` | `tddy-coder/src/run.rs:4571-4777` | `tddy-workflow-recipes/whole/wiring-tests/tests/session_continue_goals.rs` | 7 |
| M4 | test file `presenter_integration.rs`, whole | `tddy-coder/tests` | `tddy-coder-cli/tests` | 20 |
| M5 | test file `prompt_slash_skills_acceptance.rs`, whole | `tddy-coder/tests` | `tddy-coder-cli/tests` | 6 |
| M6 | test file `cli_recipe.rs`, whole, and the test `resolver_matches_exported_function` of `tddy-coder/src/recipe.rs` | `tddy-coder` | `tddy-coder-cli/tests/cli_recipe.rs` | 5 + 1 |

Engine lines for the whole files; M1 to M3 and the one test of M6 are items out of files that stay:

```json
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/presenter_integration.rs","path":"presenter_integration"},"to":"packages/tddy-coder-cli"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/prompt_slash_skills_acceptance.rs","path":"prompt_slash_skills_acceptance"},"to":"packages/tddy-coder-cli"}
{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"packages/tddy-coder/tests/cli_recipe.rs","path":"cli_recipe"},"to":"packages/tddy-coder-cli"}
```

These three lines were not checked with the engine.

**`tests/common/mod.rs`.** Both crates have one. They differ in one path (`tddy_fs_testing::DiskFs`, `tddy_fs::DiskFs`) and in
`pin_absolute_git_bin`, which only `tddy-coder`'s has. M4 needs the pin: one of its tests changes the working directory of the
process. So the pin moves into `tddy-coder-cli/tests/common/mod.rs` with its call, and `tddy-coder/tests/common/` is deleted:
what is left there, `prompt_slash_skills_lower.rs`, declares `mod common;` and uses nothing of it.

### 3. Tests

- The 46 tests in the table keep their names and bodies, apart from paths and the two changed constructors.
- M1 runs on `NativePtySpawner` and no longer on `UnusedPtySpawner`. None of the six starts a terminal.
- `default_free_prompt_start_slash_acceptance.rs` stays. Three names come from `tddy_agent_skills_start_slash`, which defines
  them; `supported_workflow_recipe_cli_names()` becomes `SHIPPED_WORKFLOW_RECIPE_CLI_NAMES`, the constant it returns.
- `run.rs`, `resume_applies_agent_from_changeset_plan_session`, needs a recipe and asserts nothing about it: it gets a
  one-goal double in `tddy-coder/src/recipe/one_goal_recipe.rs` (`#[cfg(test)]`, as
  `tddy-session-lifecycle/tests/support/one_goal_recipe.rs`). The agent still comes from the last session of the changeset.
- New, in `tddy-coder-cli/tests/session_participant_engines_acceptance.rs`:
  `every_terminal_kind_but_the_login_shell_is_refused_in_the_participants_words`. It calls `ServedRoster::start` with each of
  the eleven other `TerminalKind`s and compares code and whole text. Today's tests read only two of them, and in part. **Write it
  first, against `CoderTerminalRoster` on `master`'s code, and see it pass**, so the texts are pinned before the seam.
- New, in `tddy-workflow-recipes/src/goal_reports.rs`: a refactor output and an evaluation report are read; text that is
  neither answers `None`.

### 4. Manifests

| Package | Change |
|---|---|
| `tddy-coder` | `//packages/tddy-terminal-rpc` and `//packages/tddy-workflow-recipes` become their `/api:api`. `Cargo.toml` keeps both packages, with the comment the other `:api` edges have. Dev deps that M1 to M6 leave unused go |
| `tddy-coder-cli` | `tddy-terminal-rpc` and `tddy-workflow-recipes` move from dev deps to deps; dev dep `tddy-git/testing` |
| `tddy-demo` | `tddy-git` goes |
| `tddy-workflow-recipes/api` | `goal_reports` joins `mod.rs`; no new dep |
| `tddy-workflow-recipes/whole/wiring-tests` | nothing: it has every dep M3 needs |

`Cargo.lock` follows. No package is added, so the root lists and `crates.json` do not change. No crate from outside is added.

### 5. Checks for the builder

- `bazel test` on `:all` of `tddy-coder`, `tddy-coder-cli`, `tddy-demo`, `tddy-workflow-recipes`, its `api` and
  `whole/wiring-tests`, and `//tools/flat-dependencies:all`; `tddy-coder:test-fs_port` and `tddy-coder-cli:test-fs_port` by name.
- Compile `//packages/tddy-livekit-compat-tests:all`.
- The names of the tests before and after, and each moved test in the Bazel output.
- `scripts/run-ci-script-checks.sh` before every push.

Files: about 30. Docs at the wrap: `tddy-coder/docs/participant-host.md` (the table of surfaces, `run_main`), the two items in
`docs/dev/todo/2026-12-31-flat-t4-coder-rows-left.md`, and the measurement in `code-issues/oversized-file-run.md`.

## Decisions

- **One PR for both rows.** They share `engines.rs`, `run.rs` and the test moves, and the streak is near its limit of unmerged
  PRs. The todo file asked for one PR each.
- **The coder keeps its refusals; the binary maps kinds.** Alternative: `CoderTerminalRoster` moves to `tddy-coder-cli`. That
  is less code, but the refusals are behaviour, which a wiring crate may not hold.
- **The port traits of `tddy-terminal-rpc` do not move to its `api/` here.** `TerminalRoster` and `TerminalKind` name the
  generated `LaunchNode`, so they need a contract part for the proto and edits in the 48 files of `tddy-session-lifecycle` that
  name the crate, which #1686 is rewriting. That is `P312`. Cost: `AskedTerminal` repeats the kinds, in eight variants.
- **`terminals` is a method of `RpcSurfaces`**, not a new field of `RunEngines`: the binary builds every other service there.
- **The recipes travel in `RunGit`**, where the worktree factory is today. About a dozen signatures of `run.rs` stay as they are.
- **`build_remote_allowlist` moves to its only caller.** It is no port: it formats names.
- **Tests that run real recipes move to the wiring**, rather than being rewritten on doubles: what they check is the recipes
  with the presenter.
- **Self-review of the contract:** the two deleted rows are the two rows of the table. Neither is a cascade.
