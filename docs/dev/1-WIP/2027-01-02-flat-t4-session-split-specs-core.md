# flat-t4 n74: a split session is given its agent's launch and its worktree cut (#flat-t4 74)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-split` stops naming `tddy-coding-agent-specs` and `tddy-core`, its own tests included.
- The specs' interface gets one port, `AgentLaunches`: what renders an agent's launch from its spec. `CodingAgentRegistry` implements it, and the host hands it in where it hands in the registry today.
- The session-worktree interface gets one method, `cut_worktree`.
- The wired daemon behaves as before: the same argv, files, environment, records, messages and statuses.

## Rows cut

| Row | From | To |
|---|---|---|
| P318 | `tddy-session-split` | `tddy-coding-agent-specs` |
| P319 | `tddy-session-split` | `tddy-core` |

## The specs library part (n55c) is not needed

`2026-12-31-flat-t4-session-activity-off-specs.md` planned a library part `tddy-coding-agent-specs/launch`, moved by a node n55c before this one. No node delivered it. It first needs three contract parts (usage, agent
backend, specs) and then moves about 2,500 lines. This node calls five functions of it, all on a registry the host already injects, so five port methods replace it here. #1730 set the precedent with `AgentFiles`.

n76 (P9), n80 (P284) and n84's rest decide for themselves: they can add to `AgentLaunches` or ask for the library. `tddy-agent-launch` uses more of the module (`load_agent_registry`, `passed_env`, the hooks adapters, `embedded_spec`).

## Every use in `tddy-session-split`, on `fa0df7261`

**The specs.**

| Place | Uses | Becomes |
|---|---|---|
| `src/split_ports.rs:147` | `Arc<CodingAgentRegistry>` | `Arc<dyn AgentLaunches>` |
| `src/agent_argv.rs:3-7`, `:126-208`, `:229` | `claude_tools`, `slots::{render, SlotInputs, McpServerCommand}`, `variant_args`, `variant_hooks_args`, `HOST_AGENT_VARIANT`, `CodingAgentSpec`, `McpSlot`, the registry | the `files` library; the port; the interface's values |
| `src/svc_spawn_split_agent/launch.rs:24`, `:125`, `:172-187`, `:217-235`, `:244`, `:300` | `agent_env_base()`, `slots::render`, `render_run_argv`, `DEFAULT_ANSWER_WAIT_SECS` | the port; the interface's constant |
| `src/svc_spawn_split_agent/split_agent_pty.rs:22-35` | `AgentEnvBase::agent_env` | `agent_argv::split_agent_env`, over the port |
| `src/split_session.rs:120`, `:360` | `CodingAgentSpec` | the interface's |
| `src/split_start.rs:3`, `src/workspace_session.rs:293`, `:419` | `is_no_agent_session_type`, `NO_AGENT_SESSION_TYPE` | `tddy_workflow`, which owns them and is a dependency already |
| unit tests, `tests/split_room_hosting_port.rs:357`, `:628`, `:642` | the real registry | § 5 |

**`tddy-core`**: 19 files name it, 17 outside the wiring part. Every name has an owner this crate may use, except one function.

| Name | Owner |
|---|---|
| `Changeset`, `BranchWorktreeIntent`, `SessionMetadata`, `SessionTarget`, `changeset::update_state`, `session_lifecycle::*` | `tddy-changeset/api` (re-exported there from its format library) |
| `read_changeset_on`, `write_changeset_on` | `tddy_changeset_api::api::store` |
| `read_session_metadata_on`, `write_session_metadata_on` | `tddy_changeset_api::api::session_metadata` |
| `output::SESSIONS_SUBDIR` | `tddy_session_store_api::api::output` |
| `RemoteToolEnv` | `tddy_agent_backend_api::api::backend` |
| `session_pointer::*` | library `tddy-agent-backend/session-pointer` |
| `HookCommandParams` | library `tddy-agent-backend/hooks` |
| `workflow::ids::WorkflowState` | `tddy_workflow::ids` |
| `workflow::recipe::WorkflowRecipe` | `tddy_workflow_engine_api::api::recipe` |
| `setup_worktree_for_session_with_optional_chain_base_and_ssh_env` (`service_util.rs:493`, `workspace_session.rs:218`) | `tddy-session-worktree`, a deep module: § 3 |

## Boundaries

- No new package, part or target. No `crates.json` row, no external crate new to the workspace, no allowlist row added, no stub.
- Edges lost: P318, P319. Edges gained by `tddy-session-split`: the interfaces of the specs, the changeset, the session store, the agent backend, the workflow engine and the session worktree; the libraries
  `tddy-coding-agent-specs/files`, `tddy-agent-backend/hooks` and `tddy-agent-backend/session-pointer`.
- The specs' interface gains `tddy-agent-backend/hooks`, a library.
- `tddy-agent-launch` keeps P9 and P10, `tddy-session-lifecycle` keeps P284 and P286.
- Not touched: what the slots render, how the registry loads, the supervised shell's cut, the clone checkout.

## Placement

**Streak:** `#flat-t4`, node 74
**Unit:** standalone, one PR
**Base:** `master` (`fa0df7261`)
**Branch:** `feature/flat-t4/session-split-specs-core`

## Dependencies

n55 (#1618), n59 (#1602) and n60 (#1604) have landed. n55c is not needed, see above.

| Open PR | Overlap |
|---|---|
| **#1745** (n71) | **Build after it.** `split_ports.rs`, `svc_spawn_split_agent.rs`, `svc_spawn_split_agent/{launch, split_agent_pty, split_agent_pty_tests}.rs`, `svc_split_agent_metadata.rs`, `tests/split_room_hosting_port.rs`, both manifests, `handler_state.rs`. § 5 uses its double of `MainTerminals` |
| #1744 (n73) | `split_ports.rs`, `split_claude_cli_start.rs`, `split_codebase_branch.rs`, `svc_paired_codebase_teardown.rs`, `svc_resume_split_wiring.rs`, `svc_start_sandboxed_codebase_session.rs`, `workspace_session.rs`, `tests/split_room_hosting_port.rs`, both manifests, `handler_state.rs`, `launch_ports.rs`. Any order; the second rebases. It adds the edge to `tddy-changeset/api` too |
| #1742 (n75c) | `cli_session_worktree.rs`, `launch_ports.rs`, `session_start.rs`, `handler_state.rs` by its plan. Any order |
| #1738 (n85b), #1740 (n75b), #1743 (n85c) | one field in `launch_ports.rs` or `handler_state.rs`, one line in `tddy-agent-launch/BUILD.bazel` |

#1742, #1744 and #1745 are drafts that hold a plan only, so their overlap is read from their changesets.

**Waits for this:** n78 (P29, P14).

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P318.json` and `P319.json` are deleted.
- [x] `//tools/flat-dependencies:all`: `guard_test` fails on exactly these two edges.
- No stubs are pushed.

## Plan

### 1. The specs' interface, `packages/tddy-coding-agent-specs/api`

A new `agent_launch.rs`. Three values move in from `src/slots/mod.rs` as they are: `McpServerCommand` (`:26`), `SlotInputs<'a>` (`:39`), `RenderedSlots` (`:74`). `HookCommandParams`, a field of `SlotInputs`, comes from the hooks
library. `SlotError`, `VariantError` and `SpecError` stay in the module.

```rust
/// A host's coding agents, with what renders a launch of one from its spec.
pub trait AgentLaunches: CodingAgents {
    /// Every slot of `spec` filled from `inputs`. Writes nothing.
    fn render_slots(
        &self,
        fs: &dyn Fs,
        spec: &CodingAgentSpec,
        inputs: &SlotInputs<'_>,
    ) -> Result<RenderedSlots, AgentFilesError>;

    /// `spec`'s `run.argv` for `binary`: `values` binds the scalar parameters, `flags` those that are on.
    fn run_argv(
        &self,
        spec: &CodingAgentSpec,
        binary: &Path,
        values: &[(&str, &str)],
        flags: &[&str],
    ) -> Result<Vec<String>, AgentFilesError>;

    /// The flags variant `name` of `spec` adds to a launch.
    fn variant_args(&self, spec: &CodingAgentSpec, name: &str) -> Result<Vec<String>, AgentFilesError>;

    /// The flags variant `name` of `spec` loads the hooks file at `hooks_file` with.
    fn variant_hooks_args(
        &self,
        spec: &CodingAgentSpec,
        name: &str,
        hooks_file: &Path,
    ) -> Result<Vec<String>, AgentFilesError>;

    /// The whole environment of `spec`'s agent: what this host's base set and the spec's `pass_env`
    /// keep of `parent`, then `launch`.
    fn agent_env(
        &self,
        spec: &CodingAgentSpec,
        parent: Vec<(OsString, OsString)>,
        launch: &[(String, String)],
    ) -> Vec<(String, String)>;
}
```

- `AgentFilesError` is the interface's boxed error (`agent_files.rs`). The caller only prints it, and the box prints the same words.
- `HOST_AGENT_VARIANT` moves from `src/spec/variant.rs:9` to `api/variant.rs`: a name the spec files and their callers share.
- `impl AgentLaunches for CodingAgentRegistry` in `src/registry.rs`: one line each, to `slots::render`, `render_run_argv`, `variant_args`, `variant_hooks_args` and `self.agent_env_base().agent_env(…)`. The functions stay, for agent
  launch and `tddy-sandbox-app`.
- `slots/mod.rs` and `lib.rs` re-export the moved names from the interface, next to those they re-export today.

### 2. Claude's tool lists to the `files` library

`src/claude_tools.rs` (174 production lines, 27 tests) moves into `files/src/claude_tools.rs`, which has `workspace_exec_tool_names` already. It is tables and pure list building, and names nothing but that function. The module goes, and its callers name the library:

- `tddy-agent-launch/src/cli_harness_jail.rs:15`;
- `tddy-sandbox-app/src/{agent_spec.rs:20, host_agent.rs:29 and :450, spawn.rs:7}`;
- `tddy-daemon-rpc/whole/coding-agent-tests/tests/session_agent_replacement_acceptance.rs:20`;
- `tddy-session-split/src/{agent_argv.rs:3, split_session.rs:890, :891, :923}`;
- a doc line in `tddy-semantic-index/src/semantic_index.rs:11`.

Each of the four crates gains the library in both manifests. That changes `Cargo.lock`.

### 3. The worktree cut

`tddy-session-worktree/api/session_worktree_git.rs`:

```rust
/// The worktree a starting session is given, and the ssh environment its fetches run with.
pub struct SessionCut<'a> {
    pub repo_root: &'a Path,
    pub session_dir: &'a Path,
    pub optional_chain_base_ref: Option<&'a str>,
    pub ssh_env: &'a GitRemoteSshEnv,
}

// in trait SessionWorktreeGit
/// Cut the session's worktree from the chain base, or from the repository's default integration base
/// when there is none, and record it.
fn cut_worktree(
    &self,
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    cut: SessionCut<'_>,
) -> Result<PathBuf, String>;
```

`HostSessionWorktreeGit`, its one implementation, calls `setup_worktree_for_session_with_optional_chain_base_and_ssh_env` with the filesystem it holds.

In `tddy-session-split/src/service_util.rs`:

```rust
/// What a session's worktree is cut with on this host.
#[derive(Clone, Copy)]
pub struct WorktreeCutPorts<'a> {
    pub ports: WorktreePorts<'a>,
    pub session_worktrees: &'a Arc<dyn SessionWorktreeGit>,
}
```

`create_session_worktree`, `run_worktree_cut` and `start_workspace_session_on` take it in place of `WorktreePorts`. `push_new_branch_to_origin_if_requested` and `start_agent_clone_session_on` cut nothing through it and keep `WorktreePorts`. Both call sites stay in their `spawn_blocking` closures, with a clone of the `Arc`.

`tddy-agent-launch` passes it on:

- `LaunchSessions` (`launch_ports.rs`) and the start's struct in `opencode_cli_spawn/session_start.rs` gain `session_worktrees: Arc<dyn SessionWorktreeGit>`; `cli_branch_starts.rs:274`, `:409` fill the second.
- `CutHost` gains it too. `provision_cli_worktree` has seven parameters, so it takes a `&CutHost` in place of four of them. Callers: `opencode_cli_spawn.rs`, `svc_start_sandboxed_cli_harness_session.rs:205`.
- `workspace_branch_start.rs:88`.

`tddy-session-lifecycle/src/connection_service/handler_state.rs`: `launch_sessions()` adds `session_worktrees: self.session_worktree_git()`. It is the one place that builds a `LaunchSessions`.

### 4. The split topic

```rust
/// The coding agent a split session runs, as this host holds it: its spec, and what renders its launch.
pub struct SplitAgent<'a> {
    pub agents: &'a dyn AgentLaunches,
    pub spec: CodingAgentSpec,
}

impl<'a> SplitAgent<'a> {
    pub fn of(agents: &'a dyn AgentLaunches) -> Result<Self, Status>;
}

pub fn split_agent_spec(agents: &dyn CodingAgents) -> Result<CodingAgentSpec, Status>;

/// The split agent's whole environment, `session_tools_bin_dir` first on its `PATH`.
pub fn split_agent_env(
    agent: &SplitAgent<'_>,
    parent: Vec<(OsString, OsString)>,
    session_tools_bin_dir: &Path,
) -> Vec<(String, String)>;
```

- `split_claude_extra_args` and `prepare_split_agent_wiring` take `&SplitAgent` where they take `&CodingAgentSpec`, so neither gains a parameter. `build_split_context_dir_on` reads values only and keeps the spec.
- `split_agent_spec` keeps its name and its refusal; callers that pass a `&CodingAgentRegistry` compile unchanged.
- `SplitAgentPty` carries the computed `env`; `spawn_split_agent_pty` loses `spec` and `base`. `PointerAndSpawn` keeps the spec.
- `handler_state.rs` is unchanged here: `agents_shared()` coerces to the port.
- Callers outside the crate, both suites: `session_room_acceptance.rs:963`, `:1025`; `session_agent_replacement_acceptance.rs:692`; and the unit test `project_home_launch_tests.rs:182`.
- `Cargo.toml` of `tddy-session-split` keeps `tddy-coding-agent-specs` with the usual comment, as the interface has no Cargo package. `tddy-core` goes, and the owners come in the same way.

### 5. Tests

A deep module's tests may not name the real registry. What needs it moves to `tddy-session-split/whole/wiring-tests`, by hand, with names and assertions unchanged.

| From | Tests | To |
|---|---|---|
| `src/agent_argv.rs`, `host_spec_tests` | 4 of 5 | `tests/split_agent_host_spec.rs` |
| the same, `a_host_without_the_split_agent_refuses_a_split_session` | 1 | stays, on `NoCodingAgents` |
| `src/split_session.rs`, `tests` | 9: `every_native_filesystem_tool_is_hard_disabled`, `no_mcp_server_but_tddy_tools_is_loaded_for_the_agent`, `the_native_filesystem_tools_are_exactly_what_the_host_agent_variant_withdraws`, `the_agents_tool_server_logs_to_a_file_under_the_session_dir`, and the five of the roster's withdrawal | `tests/split_agent_flags.rs` |
| the same, `withdrawal_contract_tests` | 3 | the same file |
| the same, the two on `claude_tools` alone | 2 | stay, on the library |
| `src/svc_spawn_split_agent/split_agent_pty_tests.rs` | 2 | `tests/split_agent_environment.rs`, over `split_agent_env` with an explicit parent environment: no process variable is set and no stub agent runs |
| `tests/split_room_hosting_port.rs` | 5 | stay, with a double that refuses every call by name: these starts stop at the room, before the spec is read |

18 tests move between crates, 27 go with the tool lists. None is renamed or lost.

New:

- `tddy-session-split`, unit, on #1745's double: `the_split_agents_main_is_handed_the_environment_computed_for_it`.
- `tddy-coding-agent-specs/tests/agent_launches.rs`, through `Arc<dyn AgentLaunches>`: `the_port_renders_what_the_functions_render`, `a_refusal_through_the_port_keeps_its_words`, `the_port_computes_the_environment_from_the_hosts_own_base_set`.
- `tddy-session-worktree/whole/wiring-tests`: `a_worktree_cut_through_the_port_is_recorded_on_the_session`, `a_cut_refused_through_the_port_gives_its_reason`.

`create_session_worktree` has four callers in wiring suites: `async_start_acceptance.rs:67`, `session_list_starts_acceptance.rs:212`, `session_start_deadline_acceptance.rs:251`, `start_cancel_acceptance.rs:206`. They pass a real `HostSessionWorktreeGit`; so does `remote_cut_worktree.rs:393`. Their parts gain `tddy-session-worktree`.

Run by the builder: `:all` of `tddy-session-split` and its wiring part, `tddy-coding-agent-specs` with `api` and `files`, `tddy-session-worktree` and its wiring part, `tddy-agent-launch`, `tddy-sandbox-app`, the edited suites of the session host and the RPC crate, and `//tools/flat-dependencies:all`. CI runs the rest.

## Risks

- **Size:** about 55 files, over half of them a path only.
- **The environment tests lose their child process.** They assert the computed environment. That a child sees only what it is given stays covered one crate down, in `tddy-cli-sessions/whole/wiring-tests`.
- **`service_util.rs` is over its line budget** (open record, unclaimed) and grows by a few lines. The builder measures it, and moves the worktree cut to a child module if it grows by more than five.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **A port, not n55c's library part.** Five methods against three contract parts and a move of about 2,500 lines. The 2026-12-31 changeset preferred the library because a port has one implementation and would be injected into every launch path. Here the
   registry is injected already, so nothing new is threaded.
2. **One PR for both rows.** They share the manifests, `split_ports.rs`, `launch.rs`, `split_session.rs` and `workspace_session.rs`. If it has to be split, § 3 and the `tddy-core` table are P319 alone and can go first.
3. **The tool lists go to the library, not behind the port.** They are tables that do not depend on a host. A port would hide a constant.
4. **`cut_worktree` joins `SessionWorktreeGit`.** The trait takes the git of its caller, which is what the cut needs, and has one implementation. Alternative: `SessionWorktreeSetup`, which takes no git and no ssh environment.
5. **A struct for the cut's ports, apart from `WorktreePorts`.** The push and the clone checkout do not cut, and their tests would need a double for it.
6. **`SplitAgent` pairs the spec with the port.** Two functions would otherwise get an eighth and a fourteenth parameter.
7. **The moved names are re-exported by their own module.** The guide asks it of an implementation for its interface. It is no facade over another crate; `claude_tools`, which leaves for another crate, gets none.
8. **Self-review of the contract against this changeset:** the two deleted rows are the two the plan cuts.

## Green wave

After #1745. It waits for nothing else.
