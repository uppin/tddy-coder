# flat-t4 n27b: agent launch is given its tool host (#flat-t4 27b)

**Type**: Refactor
**Complexity**: 2/5 (one port that exists already, about 51 Rust files, most of them suites)
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch` no longer names `ProcessToolHost`. The program that builds the coding agents hands the `ToolHost` in.
- No function, type, module or test file changes place. No new port, no new package, no RPC change.

## Row cut

| Row | From | To |
|---|---|---|
| P417 | `tddy-agent-launch` | `tddy-actions` |

`ProcessToolHost` is the only item of `tddy-actions` the package uses. In `src/` outside tests that is `host_coding_agents.rs` alone; the
other eight files that name it are unit-test modules and suites, which need the dependency gone as well.

## Boundaries

- Changed: `tddy-agent-launch`, `tddy-session-lifecycle` (deep modules), `tddy-daemon`, `tddy-session-driver` (wiring), and suites of these,
  of `tddy-daemon-rpc` and of `tddy-telegram-control/whole/wiring-tests`.
- Edges gained: `tddy-session-driver` → `tddy-actions` (wiring, allowed); `tddy-session-lifecycle` → `tddy-coding-agent-specs/api`
  (an interface); `tddy-telegram-control/whole/wiring-tests` → `tddy-actions/testing` (tests only). None needs a row.
- Not touched: `tddy-actions`, `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`. No external crate is new.
- Size (`lines.py`, production / tests): `tddy-agent-launch` 36,249 / 18,389 and `tddy-session-lifecycle` 20,552 / 36,700, both over the
  limit already and about the same after. No split here: the node only adds injection.

## Placement

**Streak:** `#flat-t4`, node 27b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/agent-launch-tool-host`

## Dependencies

None. Overlap with open PRs, all of it textual:

| PR | Files in common |
|---|---|
| #1677 (n79a) | 16: `add_work_item_unit_tests.rs` and the 7 launcher suites of `tddy-daemon-rpc`; `src/test_util.rs`, 7 suites and support files of `tddy-session-lifecycle`. Different lines. Also both `BUILD.bazel`/`Cargo.toml` of `tddy-session-lifecycle`, and `Cargo.lock` |
| #1670 (n67, held) | `coding_agent_launcher.rs`, its `acp.rs`, `headless.rs` and `headless_tests.rs`, the launcher suites, and `mount_host.rs` beside `with_coding_agent_launcher`. The closest overlap: the later one merges by hand |
| #1664 (n64b, held) | `mount_host.rs`, `src/test_util.rs`, `agent_registry_support/mod.rs`, `harness_clis_support/mod.rs` |
| #1672 (n54g) | `Cargo.lock` only |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P417.json` is deleted. `guard_test` must fail on exactly that edge.
- No stubs are pushed.

## Green wave

Any time. Best right after #1677, or before it: the lines differ, so either order is a small merge.

## Plan

### 1. `tddy-agent-launch/src/host_coding_agents.rs`

| Today | Becomes |
|---|---|
| `host_coding_agents(fs: &Arc<dyn Fs>, tddy_data_dir: &Path) -> anyhow::Result<Arc<HostCodingAgents>>` | `host_coding_agents(fs: &Arc<dyn Fs>, tool_host: Arc<dyn ToolHost>, tddy_data_dir: &Path)`, same result |
| `no_coding_agents(fs: &Arc<dyn Fs>) -> Arc<HostCodingAgents>` | `no_coding_agents(tool_host: Arc<dyn ToolHost>)`, same result; `fs` only fed the process host |
| `daemon_tool_host(base: Arc<dyn ToolHost>) -> Arc<dyn ToolHost>` | unchanged; both functions still wrap the given host in it |

There is no default host: a caller that has none does not compile. `fs` of `host_coding_agents` stays, it reads `<tddyhome>/tools`.

### 2. Production callers

| Caller | Change |
|---|---|
| `tddy-daemon/src/runtime.rs` `build` | passes `Arc::new(ProcessToolHost::new(fs))` over the same `DiskFs` |
| `tddy-session-driver/src/main.rs` `session_spec` | the same; the package gains `tddy-actions` |
| `tddy-session-lifecycle/src/coding_agent_launcher.rs` `for_daemon` | no longer loads the registry. `DaemonLauncherDeps` gains `pub coding_agents: Arc<HostCodingAgents>` |
| `tddy-daemon/src/runtime/mount_host.rs` `daemon_launcher_deps` | fills it with `Arc::clone(&self.coding_agents)` |
| `DaemonCodingAgentLauncher::{new, with_identity}` | each gains a last parameter `coding_agents: Arc<HostCodingAgents>` in place of the empty default |
| `svc_host_builders/stores.rs` `default_session_agent_rosters` | `Arc::new(tddy_coding_agent_specs_api::api::NoCodingAgents)` in place of `no_coding_agents(&fs).agents_shared()` |
| `tddy-session-lifecycle/src/test_util.rs` `builtin_coding_agents(fs)` | keeps its signature; see step 3 |

With the launcher given its agents, `coding_agents_error`, its two checks (`acp.rs` `acp_agents_for`, `headless.rs`) and
`DaemonCodingAgentLauncher::with_coding_agents` have no use and go. No test sets or asserts the error.

### 3. `builtin_coding_agents` keeps its callers

It has about 90 callers outside `tddy-agent-launch`, directly and below `test_host`. It is in the production library, so it can name neither
`tddy-actions` nor `tddy-actions-testing`. It gets a private `ToolHost` in `test_util.rs`: no environment variable, an empty `PATH`, and the
two file questions answered from the given `Fs`. `daemon_tool_host` still finds the build's own `tddy-tools` beside the test binary.

### 4. Suites

- `no_coding_agents(&tddy_fs_testing::disk_fs())` becomes
  `no_coding_agents(Arc::new(tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs()).build()))`, in 20 files:
  `per_user_agent_resolve.rs`; `tddy-daemon-rpc` `add_work_item_unit_tests.rs`, `coding_subagent_acceptance.rs`,
  `whole/wiring-tests` `add_work_item_rpc_acceptance.rs`; `tddy-daemon` `relay_idle_wired_acceptance.rs`,
  `session_agent_remote_acceptance.rs`; `tddy-session-lifecycle` `stack_child_spawn_agent_tests.rs`, `claude_cli_from_spec_acceptance.rs`,
  `claude_cli_fullscreen_renderer.rs`, `claude_cli_session_acceptance.rs`, the four support modules `agent_registry_support`,
  `cursor_cli_support`, `harness_clis_support`, `project_home_support`; `whole/jail-tests` `claude_jail_support`, `sandboxed_claude_support`,
  `sandbox_behavior_acceptance.rs`, `sandboxed_session_lifecycle_acceptance.rs`; `whole/worktree-tests`
  `unified_worktree_base_acceptance.rs`; `tddy-telegram-control/whole/wiring-tests` `telegram_start_agent_from_spec.rs`.
- The launcher's 17 construction sites pass the agents they chained with `with_coding_agents`: 7 suites of `tddy-daemon-rpc`,
  `clone_placement_exec_call_acceptance.rs`, three in `coding_agent_launcher.rs`, three in `headless_tests.rs`, and
  `acp_agents_from_spec_acceptance.rs`, `headless_claude_subagent_from_spec_acceptance.rs`, `headless_subagents_from_spec_acceptance.rs`.
  A site that chained none passes `no_coding_agents(…)`.
- `tddy-agent-launch`, tests that build `ProcessToolHost`: `claude_cli_spawn_steps_tests.rs`, `cli_agent_dispatch_unit_tests.rs`,
  `start_request_checks_unit_tests.rs`, `start_effort_checks.rs` take `a_tool_host(disk_fs()).build()`. The four `EveryBinaryAt` hosts
  (`harness_from_spec.rs`, `tab_jail_launch_tests.rs`, `per_user_agent_resolve.rs`, `per_user_tab_jail_resolve.rs`) keep their `_BINARY`
  rule and ask the same fixture their two file questions.
- `tddy-agent-launch`, tests that call `host_coding_agents`: `harness_profile_start_tests.rs`, `session_provider_route_tests.rs`,
  `tool_session_route_tests.rs` pass the same fixture.
- New test in `daemon_tool_host_unit.rs`: `host_coding_agents` resolves `claude` from the host it was given.

### 5. Manifests and docs

- `tddy-agent-launch`: `tddy-actions` leaves `BUILD.bazel` and `Cargo.toml`. The three edges of Boundaries are added (the api has no Cargo
  package, and `tddy-coding-agent-specs` is listed already). `Cargo.lock`.
- `packages/tddy-agent-launch/docs/module-layout.md` and `packages/tddy-session-lifecycle/docs/coding-agent-launcher.md` name the parameters.
- `docs/dev/todo/2026-11-07-coding-agent-launcher-loads-the-registry-a-fourth-time.md` is narrowed to its three smaller leftovers.

### Checks

- `//tools/flat-dependencies:all`, green with the row gone; `grep -rn 'tddy_actions::' packages/tddy-agent-launch` finds nothing.
- `:all` of `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-session-driver`, and the `whole/` parts edited;
  `tddy-daemon`: the two suites, `test_placement`, `unbundle_endpoint`, `host_registry_load`. Suites for host tools and macOS as CI runs them.
- `scripts/run-ci-script-checks.sh`, because Cargo manifests change. Test names base against head: none disappears.

## Decisions

- **The launcher takes the daemon's agents, not a tool host.** A `tool_host` field would keep the fourth load of the same registry and its
  second error path. `runtime::build` already refuses to start on a tool file that does not load.
  The one difference: a file broken after the daemon's own load and before `for_daemon` is no longer noticed there.
- **`builtin_coding_agents` gets a small host of its own.** The alternative, a parameter, reaches about 90 call sites and every caller of
  `test_host`. The price is a few lines that repeat what `AToolHost` does.
  Its environment becomes empty, where today it is the test process's: that is what its doc comment already promises.
- **The default roster keeps knowing no agent.** `NoCodingAgents` answers every lookup as the empty registry does, so nothing changes. See
  the finding below.
- **No move.** Checked per file of the plan: every edit is a signature, an argument, a `use` line, a removed field or a new item.
- **Self-review of the contract, by the planner:** one row file is deleted, it is the one in the table, and no stub or manifest is changed.
  Every caller was found by grep for the three function names and for `tddy_actions::`; nothing was compiled.

## Found while planning, not part of this node

`tddy-daemon` never calls `DaemonSessionHost::with_coding_agents`, the only place that gives the session agent roster a registry. So in a
running daemon `roster_entry` (`session_agent_roster.rs`) finds no spec, and `transport` and `permission_policy` of a coding agent's entry are
empty, while suites that call the builder see them filled. Read from the code, not reproduced. It needs its own test and fix: build the roster
over the `coding_agents` that `DaemonSessionHost::new` is given.
