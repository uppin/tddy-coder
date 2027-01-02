# flat-t4 n24e: the RPC handlers name the host service's interface (#flat-t4 24e)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- The project-home tools ask a caller's SSH and derived hosts through a port of `tddy-host-service/api`, and no longer hold `HostServiceImpl`.
- The `gh` a session's account access runs, forked by the daemon, is built by the daemon and attached. The handlers build none.
- `tddy-daemon-rpc` names `tddy-host-service/api` only, its own tests included. Suites that need the real host service run in its wiring parts.
- The wired daemon behaves as before. No RPC, no message on the wire, no tool answer and no error text changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P138 | `tddy-daemon-rpc` | `tddy-host-service` |

## Every use, on `9e1a1a90f`

Under `packages/tddy-daemon-rpc/src`.

**The type is in the interface already; only the path changes** (to `tddy_host_service_api::api`):

| Place | Module |
|---|---|
| `project.rs:30`, `project/entries.rs:10`, `exec_tool/queue_sync.rs:89`, `exec_tool/notification_relay.rs:182`, `:204` | `multi_host` |
| `exec_tool/{notification_relay.rs:26, ports.rs:13, project_home_remote.rs:28, task_tools.rs:11, session_messages/remote_recipient.rs:13}`, `work_queue/{branch_reads.rs:12, item_writes.rs:10, project_stacks.rs:17, work_queue_queries.rs:12}` | `peer_forwarding` |
| `exec_tool/host_tools.rs:17`, `exec_tool/task_tools.rs:73-74` | `host_lifecycle` |
| `exec_tool/host_tools.rs:21` | `host_roster_port` |
| `exec_tool/project_home_start_options.rs:311` | `derived_hosts::kind_segment` |

**The host's `gh`**: `exec_tool.rs`, `work_queue.rs:67`, `work_queue/land.rs:82`, `exec_tool/work_item_git_tools.rs:34`, `work_item_git_tools/git_work.rs:29`, `project_home/daemon_home.rs:83`,
`work_queue_tools.rs:36`, `work_queue_tools/{github.rs:12, stack_tools.rs:15}`. #1733 re-types all of them; nothing is left to do here but what it leaves.

**Real work:**

| Place | Use | Goes to |
|---|---|---|
| `exec_tool.rs:53`, `:155`, `:363`, `:380`; `families.rs:248` | the late-bound `HostServiceImpl` | the port, § 1 |
| `exec_tool/project_home/daemon_home.rs:12`, `:101` | the field | the port, § 1 |
| `exec_tool/project_home/port.rs:134` | `resolve_derived_host` | the port, § 1 |
| `exec_tool/project_home_start_options.rs:11`, `ssh_config_hosts`, `derived_hosts` | `HostService::list_ssh_config_hosts`, `list_derived_hosts` | the port, § 1 |
| `lib.rs:44-54` `forked_gh`; used at `exec_tool/work_item_git_tools.rs:242`, `exec_tool/work_queue_tools/stack_tools.rs:319`, `work_queue/schedule_watch.rs:78` | builds `GithubCli::on_spawn_child_path` | the daemon, § 2 |
| `exec_tool/project_home/lifecycle.rs:183-184` | `WellKnownAgentSockets::new(fs).socket_for(os_user)` | `service_util::InstalledAgentSockets`, § 3 |
| `test_util.rs:14`, `:46-58`, `:75`, `:108` | `a_bare_host_service` | a double, § 4 |
| unit tests `exec_tool.rs:497`, `exec_tool/work_queue_tools/tests.rs:232`, `ops/delete_cleanup_unit_tests.rs:86` | the real service and `gh` | doubles, § 4 |
| `tests/` | see § 4 | § 4 |

`BUILD.bazel:40` goes; the interface at `:41` stays. `Cargo.toml` keeps `tddy-host-service`: the interface has no Cargo package of its own.

## Boundaries

- No new package, no new part, no external crate new to the workspace, no allowlist row added, no stub.
- Edge lost: P138. None gained. `lib.rs` also stops naming `tddy-spawn`; P148 stays, for its other uses.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, and the SSH and Coder protocols.

## Placement

**Streak:** `#flat-t4`, node 24, slice e
**Unit:** standalone, one PR
**Base:** `master`, once #1733 has landed. Until then this branch sits on #1733's head, `9e1a1a90f`, which sits on #1720. That head is #1733's plan; its build was not pushed when this was written
**Branch:** `feature/flat-t4/daemon-rpc-host-service`

## Dependencies

**Needs #1733 (n24d)**: the `HostGithubCli` fields, `impl HostGithubCli for Arc<T>` and `api_with_headers` are its work. Do not build them here. Rebase onto its built head before starting.
**Needs #1720 (n24c)** through it: `HostGithubCli` and the Coder ports.

| PR | Overlap |
|---|---|
| #1718 (n84b) | **Land it first.** 22 of the same files, path edits on neighbouring lines; `tests/repoint_local_gh_token.rs`, which moves here; `tests/support/mod.rs` |
| #1724 (n79), with #1717 | 17 files: `exec_tool.rs`, `project_home_start_options.rs`, `daemon_home.rs`, `lifecycle.rs`, `test_util.rs`, `tests/support/mod.rs`, `tests/repoint_local_gh_token.rs`, `tddy-daemon/src/runtime/mount.rs`, and path edits. Either order works |
| #1732 (n85a) | `daemon_home.rs`, `port.rs`, `test_util.rs`, `tests/support/mod.rs`, `mount.rs`. Any order |
| n85b (`feature/flat-t4/session-tool-families`) | `host_tools.rs`, `task_tools.rs`, `project_home_remote.rs`, `remote_recipient.rs`, `work_item_git_tools.rs`, `work_queue_tools.rs`, `stack_tools.rs`. Other lines. Any order |
| #1728 (n45b) | `mount.rs`. Any order |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P138.json` is deleted.
- [x] `//tools/flat-dependencies:all`: `guard_test` fails on exactly two edges (1 of its 65 tests), the other three targets pass: P138, and P295, which #1733's own plan commit deletes until it is built.
- No stubs are pushed.

## Plan

### 1. The caller's hosts

New file `packages/tddy-host-service/api/caller_hosts.rs`:

```rust
/// A derived host as a start is addressed at it: the daemon the session starts on, and the target
/// its agent runs on.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedDerivedHost {
    pub parent_instance_id: String,
    pub target: SessionTarget,
}

/// Why a derived-host id was not resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DerivedHostResolutionError {
    Unauthenticated,
    Listing(String),
    Unknown { id: String, listed: Vec<String> },
    Unusable { id: String, reason: String },
}

/// The hosts this daemon reaches for the caller a session token signs in.
#[async_trait]
pub trait CallerHosts: Send + Sync {
    async fn list_ssh_config_hosts(&self, session_token: &str) -> Result<ListSshConfigHostsResponse, Status>;
    async fn list_derived_hosts(&self, session_token: &str) -> Result<ListDerivedHostsResponse, Status>;
    async fn resolve_derived_host(
        &self,
        session_token: &str,
        id: &str,
    ) -> Result<ResolvedDerivedHost, DerivedHostResolutionError>;
}
```

- The two types move from `src/service/derived_host_resolution.rs` with their docs, `Display` and `Error`. An item move, so **not engine-able**: a hand move (operator, 2027-01-02).
  Other users, re-pointed: `src/{lib, service}.rs`, `tests/derived_host_resolution_acceptance.rs`, and `tddy-session-lifecycle/whole/worktree-tests/tests/orchestrator_target_start_acceptance.rs`.
- `HostServiceImpl` implements the port in that same file. The two listings build `Request::direct(List…Request { session_token, daemon_instance_id: String::new() })`, which is what
  `project_home_start_options.rs` builds today, and call the service's own methods. `resolve_derived_host` calls the existing inherent method, whose body stays.
- The generated trait `HostService` cannot be the port: it has associated stream types, so it is not object-safe.
- In `tddy-daemon-rpc`: `pub fn attach_host_service(&self, host_service: Arc<dyn CallerHosts>)` on `ExecToolRpcHandler` and `RpcHandlers`; the cell is `Arc<OnceLock<Arc<dyn CallerHosts>>>`;
  `host_service()` keeps its refusal text. `ssh_config_hosts` and `derived_hosts` take `&dyn CallerHosts` and keep their reading of `outcome` and `failure_reason`.
- `tddy-daemon/src/runtime/mount.rs:225` needs an unsizing cast of its `Arc::clone`, nothing else.

### 2. The forked `gh`

It is **not** the host's own `gh` (`DaemonSessionHost::github_cli`): that one goes through the supervisor when there is one, while this always forks from the daemon. So it has a slot of its own:

```rust
/// Attach the `gh` a session's account access asks, run as this daemon forks it. A second attach keeps the first.
pub fn attach_forked_gh(&self, gh: Arc<dyn HostGithubCli>);
```

- The cell is on `ProjectHomeHost`, beside the other late-bound ones, and its clone is in the watch and land inputs.
- None attached: a private `NoForkedGh`, every answer `GithubCliRefusal::Failed("this daemon was given no gh for its sessions' accounts".to_string())`.
- `Armer::identity` (`schedule_watch.rs:64`) gains `gh: Arc<dyn HostGithubCli>`, six parameters with `self`. Its callers are `work_queue/land.rs:334` and `work_queue_tools/queue_legs.rs:350`.
- `mount.rs` attaches `GithubCli::on_spawn_child_path(fs, BackendUserRunner::new(SpawnBackendChoice::ForkedWorker, fs))` over `DiskFs`, the same arguments, next to `attach_host_service`.
  Every start of the daemon that serves these handlers goes through there; check `RpcHandlers::from_host` and `install` for another.

### 3. The ssh-agent lookup of a worktree restore

`lifecycle.rs:183` asks `tddy_session_lifecycle::connection_service::service_util::InstalledAgentSockets`, as the crate does for `no_git_operations` (`lib.rs:64`). The daemon installs
`WellKnownAgentSockets` over `DiskFs` there, which is what this line builds. The three arms of the `match` and the warning stay. Naming `tddy-session-split`, its owner, would be a new forbidden edge.

### 4. Tests

| Item | Engine-able | Change |
|---|---|---|
| `tests/repoint_local_gh_token.rs` (3 tests) → `whole/wiring-tests/tests/` | **yes** | whole file, no `mod` fixture. Needs `GithubCli::at` |
| `tests/start_options_acceptance.rs` (7) → `whole/worktree-tests/tests/` | **no**: `mod support`, E0583 | whole file, by hand, with `#[path = "../../../tests/support/mod.rs"]` |
| `tests/project_home_start_target_acceptance.rs` (1) → `whole/worktree-tests/tests/` | **no**: same | same |
| `tests/support/mod.rs` | edit | `:25` and the field `:481` name the interface. `a_host_service_over` (`:579`), `AnOperatorHome` (`:808`), `the_gh_at` (`:914`) and the builders on them go behind the existing feature `real-worktrees`, which only the wiring parts turn on. A `#[cfg(not(...))]` twin where a shared builder calls one, as `with_worktree_operations` has |
| `tests/project_update_delete_acceptance.rs:22` | edit | path only |
| `test_util.rs`: `a_bare_host_service` | edit | an in-crate double of `CallerHosts` over the host's `user_resolver`: an unknown token is `Status::unauthenticated("invalid or expired session")`; otherwise no hosts, outcome `Ok`; resolving is `Unknown { id, listed: vec![] }` |
| `exec_tool.rs:497` | edit | attaches that double |
| `work_queue_tools/tests.rs:232`, `ops/delete_cleanup_unit_tests.rs:86` | edit | a `gh` that refuses |

- The lists in `bazel/acceptance/` that name the three suites change: `daemon-rpc`, `flat-api-{actions-api, fs-entry-points, remote-shell-api, ssh-key-api}`, `flat-ports-{changeset-format, sandbox-values}`.
- **To check while building**: a suite that reads the listing of the bare service, which today reads the test machine's real `~/.ssh/config`; and a suite that reached the forked `gh` on `PATH`.
  Both fail at run time, not at compile time.
- The two suites that move to `worktree-tests` get real worktree operations there, by the feature. Check that neither test relies on their absence.
- Add one unit test: an identity asked with no `gh` attached is refused by name.

## Where a seam changes behaviour

| Seam | Before | Now |
|---|---|---|
| handlers with no forked `gh` attached | ran the `gh` on the spawned child's `PATH` | `gh could not answer: this daemon was given no gh for its sessions' accounts` |
| a process that installed no agent lookup, restoring a worktree | looked the socket up itself | warns `restore_worktree: could not look for <user>'s ssh-agent (no ssh-agent lookup is installed in this process); …` and fetches with the ambient environment |

The daemon attaches and installs both, so neither is reached there.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **A new small port, not three.** Listing and resolving are one question, "which hosts can this caller start on", asked of one service under one token.
2. **Its listings answer the generated messages.** The alternative was values of our own, which would move the reading of `outcome` into the service and could change its two default texts.
3. **The forked `gh` keeps a slot of its own.** Using the host's `gh` would be one attach fewer, but under a supervisor it runs elsewhere, so it changes behaviour. Worth asking the operator as a
   separate change; not in a refactor.
4. **The process-wide agent lookup is used**, as in #1719 and #1733.
5. **The name `attach_host_service` stays**, so the daemon and the fixtures do not change.
6. **Self-review of the contract against this changeset:** the one row deleted here is the one the plan cuts. P295, absent too, is #1733's.

## Green wave

After #1733 and #1718. Can be built beside n85b.
