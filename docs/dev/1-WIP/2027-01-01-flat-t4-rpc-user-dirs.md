# flat-t4 n83a: the RPC families are given the user directories (#flat-t4 83a)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- The RPC handlers of `tddy-daemon-rpc` resolve a user's sessions base, projects directory and repos base through the `UserDirs` port of
  `tddy-daemon-kernel/api`, which their host hands them.
- Everything else the crate takes from `tddy-daemon-kernel` is named where it is defined: the kernel's interface, its config library and
  its privilege library.
- No function, type, module or test file changes place. No behaviour changes, and no RPC.

## Rows cut

| Row | From | To |
|---|---|---|
| P131 | `tddy-daemon-rpc` | `tddy-daemon-kernel` |

The kernel's other two rows, P13 (`tddy-agent-launch`) and P289 (`tddy-session-lifecycle`), stay. They need moves.

## What the crate takes from the kernel

Every use of `tddy_daemon_kernel` in `src/` and `tests/` of the crate, on `0dc78ec4e`: 137 in 58 files of `src/`, 59 in 19 files of `tests/`.

| Item | Where it is defined | Change |
|---|---|---|
| `SessionUserResolver`, `SessionsBaseResolver`, `HOST_DOCUMENT_FRAME_BYTES`, `now_unix_ms`, `trim_to_option` | `tddy_daemon_kernel_api::api` | path |
| `daemon_identity`, `peer_calls`, `peer_forwarding`, `operator_channel`, `session_notification` (all items used), `live_sessions::LiveSessions` | the same | path |
| `config::{DaemonConfig, AppDebugToolsConfig, UserMapping}` | `tddy_daemon_kernel_config` | path |
| `user_paths::home_dir_for_user` (`orchestrator_reach.rs`, `clone_destination.rs`) | `tddy_daemon_kernel_privilege` | path |
| `user_paths::{sessions_base_for_user, projects_path_for_user, repos_base_for_user}` | the kernel | the port: 42 calls in `src/`, 1 in `tests/` |
| `user_paths::OsUserDirs` | the kernel | the port: 6 in `src/`, 8 in `tests/` |

Nothing else of the kernel's implementation is used. The crate names no glob of it.

## Boundaries

- Classes touched: `tddy-daemon-rpc`, `tddy-session-lifecycle` (deep modules); `tddy-daemon-rpc/whole/wiring-tests` and
  `/worktree-tests` (wiring, tests only; manifests).
- Edges gained: `tddy-daemon-rpc`, and the two `whole/` parts that compile its `tests/support`, → `tddy-daemon-kernel/config`;
  `tddy-daemon-rpc` → `tddy-daemon-kernel/privilege`. Both are libraries. `tddy-daemon-kernel/api` is a dependency already.
- No new external crate, no allowlist row, no stub.
- `tddy-daemon-kernel` and `tddy-daemon` do not change. The suites under `whole/` keep the kernel: a wiring part may name it.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`.
- Size: both deep modules are over the line limit already (`lines.py`: 27,414 / 22,486 and 20,617 / 36,736). This adds a few fields and
  one accessor to them, and nothing to a file that is not listed here.

## Placement

**Streak:** `#flat-t4`, node 83a
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/rpc-user-dirs`
**Why standalone:** the port is on `master` (#1481), and so is #1677, which shared most of these files.

## Dependencies

None to compile. Overlap with open PRs, by their plans:

| PR | Files |
|---|---|
| #1670 (n67) | `exec_tool.rs`, `catalog/subagent_row.rs`, `test_util.rs`, `BUILD.bazel` and `Cargo.toml` of `tddy-daemon-rpc`; `handler_state.rs`; suites that it moves to a new part. That part needs `tddy-daemon-kernel/config` too if this lands first |
| #1664 (n64b) | `handler_state.rs` |

Lines differ, so a rebase is mechanical. Land one at a time.

After this: n39b (P528) changes `DaemonSessionHost::new`, and P289 later takes `OsUserDirs` out of `tddy-session-lifecycle`. See _Decisions_.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P131.json` is deleted.
- [ ] `//tools/flat-dependencies:all` fails on exactly `tddy-daemon-rpc -> tddy-daemon-kernel`. **Not run yet**: the host was under its
      disk limit for Bazel.
- No stubs are pushed.

## Green wave

Any time. One lane, one pass.

## Plan

### 1. The host hands out the port

`tddy-session-lifecycle/src/connection_service/handler_state.rs`, beside `fs()`, `git()` and `tddy_data_dir()`:

```rust
/// Where a user's sessions, projects and repositories live, for a handler sharing this host's state.
#[must_use]
pub fn user_dirs(&self) -> Arc<dyn tddy_daemon_kernel_api::api::UserDirs> {
    Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs)
}
```

The three places of that file that build `OsUserDirs` (`presenter_observer_deps`, `agent_roster`, `split_sessions`) call it.

The port, unchanged:

```rust
pub trait UserDirs: Send + Sync {
    fn sessions_base_for_user(&self, os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf>;
    fn projects_path_for_user(&self, os_user: &str, config_dir: Option<&Path>) -> Option<PathBuf>;
    fn repos_base_for_user(&self, os_user: &str, repos_base_path: &str) -> Option<PathBuf>;
}
```

### 2. The handlers hold it

A field `user_dirs: Arc<dyn UserDirs>`, filled from `host.user_dirs()`:

| Holder | Filled in |
|---|---|
| `ExecToolRpcHandler` | `from_host` |
| `ProjectRpcHandler` | `from_host` |
| `WorkQueueRpcHandler` | `from_host` |
| `AutomationDelivery` | `from_host` |

and, cloned from `ExecToolRpcHandler`:

| Holder | Filled in |
|---|---|
| `DaemonProjectHome` | `project_home_port` |
| `DaemonSessionMessages` | `run_session_message_tool` |
| `DaemonRelayPorts` | `start_notification_relay` |
| `DaemonStackTools` | `work_queue_tool_port` |
| `item_file_ops::FileEnv`, from `DaemonStackTools` | `run_stack_op` |

`CatalogRpcHandler` resolves no user directory and gets no field. No public constructor changes its signature.

### 3. The calls

Each call keeps its arguments and its refusal: `sessions_base_for_user(u, d)` becomes `self.user_dirs.sessions_base_for_user(u, d)`.

| Family | Files (calls) |
|---|---|
| exec tools, 17 | `automation_runner` (1), `base_freshness` (1), `notification_relay` (2), `orchestrator_reach` (1), `ports` (1), `project_home` (2), `project_home_remote` (2), `session_messages` (1), `session_messages/inbox_watch` (1), `watch_events` (1), `watch_wake` (2), `project_home/daemon_home` (1), `project_home/listing` (1) |
| project, 12 | `add_to_host` (2), `coordinate_handlers` (7), `orchestrator_defaults` (1), `soft_delete` (2) |
| work queue, 13 | `branch_reads` (4), `item_writes` (2), `project_stacks` (2), `pull_base_rpc` (1), `repoint_rpc` (2), `session_file_source` (1), `work_queue_queries` (1) |

`&OsUserDirs` becomes `self.user_dirs.as_ref()` in `exec_tool/ports.rs` (3: `resolve_exec_tool_worktree`), `project_home/port.rs` (2) and
`project_home/lifecycle.rs` (1), the last three for `project_main_repo_on_host`.

Three free functions resolve a directory themselves. Each is given the directory instead, so none gains a parameter:

```rust
// project_home/listing.rs: in place of `tddy_data_dir` and `os_user`. `None` stays what it is: no main branch is read.
pub(super) fn session_rows(
    records: &dyn SessionRecords,
    fs: &Arc<dyn Fs>,
    sessions_base: &Path,
    projects_dir: Option<&Path>,
    live: &LiveSessions,
) -> anyhow::Result<Vec<SessionRow>>

// project_home/daemon_home.rs: in place of `tddy_data_dir` and `os_user`.
pub(super) fn registered_project(
    fs: &Arc<dyn Fs>,
    projects_dir: Option<&Path>,
    project_id: &str,
) -> Result<ProjectData, String>

// work_queue/session_file_source.rs: in place of `os_user` and `tddy_data_dir`.
pub(crate) fn session_file_read_of(
    fs: &Arc<dyn Fs>,
    sessions_base: Option<&Path>,
    queue_project_id: &str,
    queue_owner_session_id: &str,
    named_session_id: Option<&str>,
    scope: SessionFileScope,
) -> Result<(HostDocumentScope, String), String>
```

The last two keep "could not resolve projects path" and "could not resolve the sessions path" for `None`, so each caller reports the
refusal as it does today. Each has one or two callers: `daemon_home.rs`; `project_home/port.rs`; `item_files.rs` and `item_file_ops.rs`.

### 4. Paths

The rest of the first table, in `src/` and `tests/`. `tests/support/mod.rs` is compiled into the two `whole/` parts as well.
Afterwards `grep -rE '\btddy_daemon_kernel\b' packages/tddy-daemon-rpc/{src,tests}` finds nothing.

### 5. Suites

| Suite | Change |
|---|---|
| `app_debug_eval_acceptance`, `app_debug_gate_acceptance`, `app_debug_inspect_acceptance`, `app_debug_logs_acceptance` | each builds its tools with a `DaemonSessionHost` in scope: `host.user_dirs()` for `Arc::new(OsUserDirs)`, twice each |
| `rpc_handlers_acceptance` | `self.host.user_dirs().projects_path_for_user(…)` in `with_a_registered_project` |

No suite needs a double, none moves, and no assertion changes. No test is added: the same resolver is asked with the same arguments, and
the suites of the three families cover the calls.

### 6. Manifests

- `tddy-daemon-rpc/BUILD.bazel`: out `//packages/tddy-daemon-kernel`; in `/config:tddy-daemon-kernel-config` and
  `/privilege:tddy-daemon-kernel-privilege`. `Cargo.toml` the same, with its comment at line 10.
- `whole/wiring-tests`, `whole/worktree-tests`: in the config library; the kernel stays.
- `Cargo.lock`.

### Checks before a push

- `//tools/flat-dependencies:all` with the row gone.
- `bazel test` on `:all` of `tddy-daemon-rpc`, its two `whole/` parts, and `tddy-session-lifecycle`, in batches of about 10 targets.
- `scripts/run-ci-script-checks.sh`, since `Cargo.toml` files change. Test names before and after.

## Decisions

- **The port comes from the host, not from a new argument.** Every handler is built by `from_host(&DaemonSessionHost)` and takes its
  filesystem, git and resolvers from it. `RpcHandlers`, `TestDaemon`, the daemon and some 60 suites then do not change. The alternative,
  an argument of each `from_host` or of `DaemonSessionHost::new` (about 150 calls), is n39b's change and would be made twice.
- **The host still builds `OsUserDirs` itself.** That is the state today, in five files of `tddy-session-lifecycle`, and row P289 holds
  the edge. The accessor leaves one place to change when the composition root hands it over. **This is the point to challenge in
  review:** the port is injected into the handlers here, and not yet into the host.
- **The free functions take a directory, not the port.** With the port, `session_file_read_of` would have 8 parameters.
- **`home_dir_for_user` is called from the library, not added to the port.** It is already a stateless function of
  `tddy-daemon-kernel-privilege`, which a deep module may name.
- **Self-review of the contract:** one row, one edge, and the plan removes every use behind it. Nothing is left out.

## TODO

- [ ] Run the guard on the contract commit.
- [ ] Steps 1 to 3.
- [ ] Steps 4 to 6.
- [ ] Guard green with the row gone; changelog entries.
