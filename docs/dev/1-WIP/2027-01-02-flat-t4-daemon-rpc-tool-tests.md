# flat-t4 n85c1: the tests of the RPC handlers that run real tools have a part of their own (#flat-t4 85c1)

**Type**: Refactor (tests only)
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- 21 suites of `tddy-daemon-rpc/tests` run real exec tools. They move, unchanged, to a new tests-only part, `packages/tddy-daemon-rpc/whole/tool-tests`.
- `test_util` and `tests/support` stop installing the tool engine. A test that needs it passes it in.
- This prepares #1743 (85c), which cuts P151: the guard counts the edges of tests too, so no suite left in `tests/` may need the engine.

## Rows cut

None. P151 stays until #1743: `src/` still names `tddy-tool-engine`.

## Boundaries

- No production line changes. `src/test_util.rs` is the only file of `src/` touched.
- No test is added, lost, renamed or changed in what it asserts.
- Not done here: the two uses of the engine in suites that stay, `project_update_delete_acceptance.rs:1098` (a tool name) and `rpc_handlers_acceptance.rs:31,91,173` (the service adapter), and `tests/support/mod.rs:52`
  (`EXEC_TOOL_SERVICE`). They change with the code they name, in #1743. `task_tools_acceptance.rs:28,31` is #1738's.

## Placement

**Streak:** `#flat-t4`, node 85, slice c, part 1
**Unit:** standalone, one PR
**Base:** `master` (planned on `04133629f`)
**Branch:** `feature/flat-t4/daemon-rpc-tool-tests`

## Dependencies

| PR | Relation |
|---|---|
| #1724 (79) | needed, and on `master`: `SessionTools` and `DaemonSessionHost::with_session_tools` |
| #1739 (24e) | **either order.** It moves two more suites that run tools, and edits `test_util.rs` and `tests/support`: see _Decisions_ 1 |
| #1732 (85a), #1738 (85b) | either order. #1738 edits `BUILD.bazel` and `Cargo.toml` of this package, and the root lists |
| #1728, #1740 | the root lists and `Cargo.lock` only |
| #1743 (85c) | **needs this PR** |

## Plan

### 1. The suites

To `packages/tddy-daemon-rpc/whole/tool-tests/tests/`, each `<name>_acceptance.rs`. Tests passed on `04133629f`:

| Suite | Tests | Suite | Tests |
|---|---|---|---|
| `cross_host_answer_wait` | 7 | `session_display_name` | 13 |
| `execute_tool` * | 5 | `session_follow` | 10 |
| `orchestrator_delivery` | 3 | `spawn_capable_session_tools` | 3 |
| `orchestrator_lsp` | 5 | `spawner_read_scope` | 4 |
| `project_home_answer_permission` | 5 | `start_session_tool` | 6 |
| `project_home_answer_question` | 2 | `stream_execute_tool` * | 3 |
| `project_home_read_only_exec_tools` | 2 | `terminate_session` | 9 |
| `project_home_terminal_keys` | 8 | `tool_call_log` * | 6 |
| `project_home_terminal_read` | 7 | `workspace_session_exec_tool` * | 1 |
| `project_home_terminal_styles` | 9 | `worktree_operations_refusal` | 3 |
| `project_home_turn_control` | 8 | **Total: 21 suites** | **119** |

\* fails already when the host has no exec tools. The other 17 run project-home tools, which the handler still calls in the engine directly; they need it on the host from #1743 on.

- `tests/host_git/mod.rs` moves with them: `project_home_read_only_exec_tools` and `stream_execute_tool` are its only users.
- 16 of them use `tests/support`, which stays: `mod support;` becomes `#[path = "../../../tests/support/mod.rs"] mod support;`, as in the other parts.
- Nothing else in them changes, except the calls of section 3.

### 2. The part

- `whole/tool-tests/{BUILD.bazel, Cargo.toml, README.md}` in the shape of `whole/worktree-tests`: `testonly`, `lib = False`, `test_compile_data` for the shared fixtures, and the same `test_bins`, ripgrep and
  `TDDY_TOOLCHAIN_DIR` (with its own path). Dependencies: only what the 21 suites, `support` and `host_git` name.
- Features: `real-tools` on. `real-worktrees` and `session-stores` off: `worktree_operations_refusal` tests a host without worktree operations.
- Registered in `members` of the root `Cargo.toml`, both lists of the root `BUILD.bazel`, and `tools/flat-dependencies/crates.json` (`tddy-daemon-rpc-whole-tool-tests`, class `wiring_tests_only`). `Cargo.lock` through `//:crates_repin`.
- `tddy-daemon-rpc` drops the dev-dependencies that only these suites used: `tddy-agent-skills-start-slash`, and `tddy-sandbox/api`. The builder checks `test_bins` and `test_data` the same way.
- The target names in seven files of `bazel/acceptance/`: `daemon-rpc`, `flat-api-{actions-api, fs-entry-points, remote-shell-api, ssh-key-api}`, `flat-ports-{changeset-format, sandbox-values}`.
- Two comments name a moved file: `whole/wiring-tests/tests/cross_host_watch_acceptance.rs:16`, `tddy-session-activity/whole/wiring-tests/tests/cross_host_presence_unit.rs:6`.
  `docs/architecture.md` (_`test_util`_) says who installs the tools.

### 3. Who installs the engine

```rust
// src/test_util.rs
impl TestDaemon {
    /// Install the handlers on `host` as it is: a host given no exec tools refuses them by name.
    pub fn from_host(host: DaemonSessionHost) -> Self;          // no longer calls with_session_tools
}
/// Unchanged signature: a host with no exec tools.
pub fn test_service(fs: Arc<dyn Fs>, sessions_base: PathBuf, assembly: HostAssembly) -> TestDaemon;
/// [`test_service`] over a host that runs its sessions' tools with `tools`.
pub fn test_service_with_tools(
    fs: Arc<dyn Fs>, sessions_base: PathBuf, assembly: HostAssembly,
    tools: tddy_tool_engine_api::api::session_tools::SessionTools,
) -> TestDaemon;
```

- `tests/support/mod.rs:508` becomes `with_exec_tools(host)`, two functions behind the feature `real-tools`, beside `with_worktree_operations`. The feature is declared in `tddy-daemon-rpc` and is on in `whole/{wiring-tests, worktree-tests, tool-tests}`.
- **49 files outside `tests/`** build a `TestDaemon` themselves: 36 in `whole/wiring-tests`, 9 in `whole/worktree-tests`, 3 in `whole/coding-agent-tests`, and `tddy-daemon/tests/relay_idle_wired_acceptance.rs`. Each passes the engine:
  `from_host(host.with_session_tools(tddy_tool_engine::session_tools()))`, or `test_service_with_tools`. So no wiring suite changes what it runs on. All four packages depend on the engine already.
  Find them with `git grep -lE 'tddy_daemon_rpc::test_util'` and a call of `TestDaemon::from_host(` or of that `test_service(`.
- No change: `TestDaemon::serving` and `RpcHandlers::install` (their hosts already say what tools they have), `relay_forwarding_acceptance`, and the six `conversation_worktree_*` suites, which go through `conversation_host`.
- Of the moved suites, `execute_tool` (5 calls), `tool_call_log` (6), `workspace_session_exec_tool` (1) and `host_git` (1) pass it too.

## Draft PR contract

No row is cut, so there is no red guard. The contract is the baseline, on `04133629f` with Bazel:

- [x] The 21 suites and the two of _Decisions_ 1: 23 targets, 127 tests, all passed, none ignored.
- [x] **Probe, not committed:** with the engine taken out of `from_host` and of `tests/support`, `//packages/tddy-daemon-rpc:all` ran 53 targets. 49 passed. The four that failed are the four marked above, because "this host has no exec
  tools installed, so {tool} cannot run". No suite that stays fails, so none needs a double.
- [ ] After the work: the same 119 tests pass in `//packages/tddy-daemon-rpc/whole/tool-tests:all`, and the 32 other targets of `//packages/tddy-daemon-rpc:all` pass.
- [ ] The names of all tests in `tddy-daemon-rpc` and its parts, before and after, are the same set.
- [ ] `//tools/flat-dependencies:all` passes with the allowlist unchanged, and `tests/` no longer calls `tddy_tool_engine::session_tools()` outside `rpc_handlers_acceptance.rs` and the feature `real-tools`.

## Size

By `tools/flat-dependencies/lines.py`, without blank lines and comments:

| Package | Before | After |
|---|---|---|
| `tddy-daemon-rpc`, tests | 16,381 | about 9,700 |
| `whole/tool-tests` | | about 6,700 |

#1743 says about 7,500 for the first; it is more. It is under the limit of 10,000, and #1739 takes three more suites out.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **21 suites, not the 23 of #1743's plan.** `project_home_start_target` and `start_options` are moved by #1739 to `whole/worktree-tests`, which may name the engine, because they use the real host service. Moving them here as well would
   only be undone. Until #1739 lands they stay in `tests/` and pass on a host with no tools, as the probe shows. So neither PR waits for the other; #1743 needs both.
2. **A new part**, not `whole/wiring-tests` (23,403 lines, over the limit) and not `whole/worktree-tests` (7,589; it would pass 10,000, and its feature would break `worktree_operations_refusal`).
3. **The engine leaves `test_util` here, not in #1743**, so that #1743 changes production code and not 49 suites. The alternative, a default in `test_util` with an opt-out, keeps the edge P151 is about.
4. **A feature for `tests/support`**, as `real-worktrees` and `session-stores` are: about 40 suites use its builders and change nothing.
5. **Moved by hand or by the engine** is the orchestrator's call when it is built. These are test files with no callers; `move_test_binary_to_crate` does not carry `test_bins`.

## Green wave

Now. It waits on nothing.
