# flat-t4 n66: workspace jails behind the sandbox api (#flat-t4 66)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-sandbox/api` gains the workspace-jail values and ports: a live jail, what builds one, what it is built
  over, and the jails a host holds.
- `tddy-daemon-rpc` and `tddy-session-split` name only that api.
- `tddy-session-lifecycle` hands the split topic its jails as one port.
- No behaviour changes in the daemon.

## Rows cut

| Row | From | To |
|---|---|---|
| P132 | `tddy-daemon-rpc` | `tddy-daemon-sandbox` |
| P322 | `tddy-session-split` | `tddy-daemon-sandbox` |

P14 (`tddy-agent-launch`, n78) and P290 (`tddy-session-lifecycle`, n81) name session jails, tab jails and plan building
too. They stay.

## Boundaries

- New edges: `tddy-daemon-rpc`, `tddy-session-split` -> `tddy-daemon-sandbox/api`; the api -> `tddy-rpc` (library) and
  `tddy-service-interface` (interface), and the proc macro `async-trait`, which the crate already uses. No external
  crate is new, and no package is new.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; how a jail is planned, spawned, spoken to and
  stopped; the registry's `stop_all` and `Drop`; `JailRelaunch`, except for its imports.
- Not moved: `WorkspaceSandboxRegistry` (it holds a mutex and logs), `JailedWorkspaceSandboxProvisioner`,
  `WorkspaceSandboxLayout`, `sandbox_error_to_status`.
- Size (`lines.py`, production / tests): `tddy-daemon-rpc` 25,666 / 42,636, `tddy-session-lifecycle` 19,911 / 44,982
  and `tddy-agent-launch` 36,025 / 20,992 are over the limit and get import paths and a few lines.
  `tddy-session-split` 4,233 / 2,254, `tddy-daemon-sandbox` 4,978 / 1,911, its api 49 / 0. About 25 lines move to the
  api, plus the new port. Treatment: none.
- Code issue
  [workspace_tool_sandbox.rs](../../../packages/tddy-daemon-sandbox/docs/code-issues/oversized-file-workspace-tool-sandbox.md):
  the moved declarations are about 65 of its 725 lines. It stays over 500, so the record gets a new measurement and stays
  open.

## Placement

**Streak:** `#flat-t4`, node 66
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/daemon-sandbox-api`
**Why standalone:** neither row names the sandbox runner, so it does not need n47.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1617 (n49, ready) | `tddy-session-split/tests/split_room_hosting_port.rs` (same `SplitSessions` literal), `tddy-session-lifecycle/src/`: `handler_state.rs`, `local_exec_tools.rs`, `test_util.rs`; `Cargo.lock` |
| #1623 (n47, ready) | `tddy-session-lifecycle/src/connection_service/`: `local_exec_tools.rs`, `local_exec_tools_user_shell_unit_tests.rs`, `svc_host_builders.rs`, `svc_host_builders/stores.rs`; `Cargo.lock` |
| #1618 (n55, ready) | `Cargo.lock` only |
| #1620 (n52, draft; planned edits) | `BUILD.bazel` of `tddy-session-split` and `tddy-daemon-rpc`, `Cargo.toml` of `tddy-session-split`, `handler_state.rs`, `Cargo.lock` |
| #1622 (n45, draft; planned edits) | `BUILD.bazel` of `tddy-daemon-rpc`, `handler_state.rs` |

All are neighbouring lines, not the same change.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P132.json` and `P322.json`, so `guard_test` fails on exactly those two edges
until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1. Best after #1617 and #1623, which are ready and edit the same files.
**Greenable independently:** yes.
**Blocks:** n78 (P14), n81 (P290).

## Plan

### 1. `tddy-daemon-sandbox/api`

`BUILD.bazel` gains `proc_macro_crates = ["async-trait"]` and the deps `//packages/tddy-rpc` and
`//packages/tddy-service-interface`. `mod.rs` declares `pub mod workspace_jail;` and exports its names, so callers write
`tddy_daemon_sandbox_api::api::WorkspaceSandbox`.

`api/workspace_jail.rs`. The first four are moved from `src/workspace_tool_sandbox.rs` with their docs:

```rust
pub enum ToolDispatchOutcome {
    Ran(ExecuteToolResponse),
    TransportFailed(String),
}

#[async_trait]
pub trait WorkspaceSandbox: Send + Sync {
    async fn execute_tool(&self, req: &ExecuteToolRequest) -> ToolDispatchOutcome;
    fn stop(&self);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSandboxSpec {
    pub session_id: String,
    pub session_dir: PathBuf,
    pub worktree_path: PathBuf,
}

#[async_trait]
pub trait WorkspaceSandboxProvisioner: Send + Sync {
    async fn provision(
        &self,
        spec: &WorkspaceSandboxSpec,
    ) -> Result<Arc<dyn WorkspaceSandbox>, SandboxError>;
}
```

The fifth is new:

```rust
/// The workspace jails a host holds, by the session each one serves.
#[async_trait]
pub trait WorkspaceJails: Send + Sync {
    /// Build the jail of `spec`'s session and hold it under that session's id. A jail that will not
    /// come up is the error, and nothing is held.
    async fn provision(&self, spec: &WorkspaceSandboxSpec) -> Result<(), Status>;
    /// The jail held for `session_id`.
    async fn get(&self, session_id: &str) -> Option<Arc<dyn WorkspaceSandbox>>;
    /// Stop holding the jail of `session_id`, and answer with it. The caller stops it.
    async fn remove(&self, session_id: &str) -> Option<Arc<dyn WorkspaceSandbox>>;
}
```

### 2. The implementation: `tddy-daemon-sandbox`

- `src/workspace_tool_sandbox.rs` loses the four declarations and imports them from the api. It does not re-export them.
  Its existing re-export of `workspace_sandbox_platform_support` and `RUNNER_PID_FILE` stays as it is.
- New `src/workspace_jails.rs`, `pub mod` in `lib.rs`:

```rust
pub struct HostWorkspaceJails { registry: Arc<WorkspaceSandboxRegistry>, provisioner: Arc<dyn WorkspaceSandboxProvisioner> }
impl HostWorkspaceJails {
    pub fn new(registry: Arc<WorkspaceSandboxRegistry>, provisioner: Arc<dyn WorkspaceSandboxProvisioner>) -> Self;
}
```

  Its `WorkspaceJails::provision` is what `SplitSessions::provision_workspace_tool_sandbox` does today, in the same order:
  provision, map the error with `crate::sandbox_session::sandbox_error_to_status`, insert. `get` and `remove` call the
  registry.
- `lib.rs` keeps `pub use tddy_daemon_sandbox_api::api`, so users of the implementation name
  `tddy_daemon_sandbox::api::…`.

### 3. `tddy-session-split` (P322)

Every use of the crate, tests included (`git grep tddy_daemon_sandbox`):

| File | Uses | Becomes |
|---|---|---|
| `src/split_ports.rs` | fields `workspace_sandboxes: Arc<WorkspaceSandboxRegistry>`, `workspace_sandbox_provisioner: Arc<dyn WorkspaceSandboxProvisioner>` | one field `workspace_jails: Arc<dyn WorkspaceJails>` |
| `src/svc_provision_workspace_tool_sandbox.rs` | `sandbox_error_to_status`; provision, then insert | `self.workspace_jails.provision(&spec).await?`; its log line stays after it |
| `src/svc_start_sandboxed_codebase_session.rs` | `.remove(..)`, `.get(..)` on the registry | the same calls on the port |
| `src/workspace_session.rs` | `WorkspaceSandboxSpec` | api |
| `tests/split_room_hosting_port.rs` | `JailedWorkspaceSandboxProvisioner::new`, `WorkspaceSandboxRegistry::new` | a double in the file, below |

The suite only fills the two fields: no start in it reaches a jail. The double `NoWorkspaceJails` refuses `provision` with
a status that says so and holds nothing. With it, the dev-dependencies `tddy-actions-testing` and `tddy-sandbox-testing`
have no use left and go from `BUILD.bazel` and `Cargo.toml`.

`tddy-session-lifecycle`'s `handler_state.rs` (`split_sessions`), the only other `SplitSessions` literal, fills the field
with `Arc::new(HostWorkspaceJails::new(Arc::clone(&self.workspace_sandboxes), Arc::clone(&self.workspace_sandbox_provisioner)))`.
Both are the host's own `Arc`s, so the split topic and the tool dispatch go on sharing one registry.

### 4. `tddy-daemon-rpc` (P132)

| File | Uses | Becomes |
|---|---|---|
| `src/test_util.rs` | `WorkspaceSandboxProvisioner` | api |
| `tests/workspace_sandbox_resume_acceptance.rs`, `tests/workspace_tool_sandbox_acceptance.rs` | `ToolDispatchOutcome`, `WorkspaceSandbox`, `WorkspaceSandboxProvisioner`, `WorkspaceSandboxSpec` | api |

The suites of `whole/wiring-tests` name the real provisioner. That package is wiring, keeps its edge and does not change.

### 5. Import paths only

| Crate | Files |
|---|---|
| `tddy-session-lifecycle` (keeps P290) | `src/connection_service.rs`, `src/test_util.rs`; in `src/connection_service/`: `local_exec_tools.rs`, `svc_host_builders.rs`, `svc_host_builders/stores.rs`, `jail_relaunch_unit_tests.rs`, `local_exec_tools_user_shell_unit_tests.rs`, `workspace_sandbox_roster_dispatch_unit_tests.rs` |
| `tddy-agent-launch` (keeps P14) | `src/jail_relaunch.rs`, with its doc link |
| `tddy-daemon` (wiring) | `tests/remote_managed_worktree_cross_host_acceptance.rs` |
| `tddy-daemon-sandbox/whole/wiring-tests` | `tests/declared_tools_workspace_jail_acceptance.rs` |

`WorkspaceSandboxRegistry` keeps its path, so a `use` list that names it beside a moved name is split in two.

### 6. Manifests and docs

- `BUILD.bazel` of `tddy-session-split` and `tddy-daemon-rpc` name `//packages/tddy-daemon-sandbox/api` instead of the
  crate. Their `Cargo.toml` keep the dependency, because an api has no Cargo package.
- `Cargo.lock`: the `tddy-session-split` entry loses the two dev-dependencies.
- At wrap: the parts table and the list of light callers in `tddy-daemon-sandbox/docs/architecture.md`.

## Suites

No suite moves and none is new. `workspace_tool_sandbox_acceptance` and `workspace_sandbox_resume_acceptance` in
`tddy-daemon-rpc` start, refuse, resume and delete a sandboxed session through the host's own `split_sessions()`, so they
run `HostWorkspaceJails`, its `FAILED_PRECONDITION` for an unsupported host included. Their assertions stay.

`/green` builds the four changed libraries, `tddy-daemon-sandbox`'s callers whose files change, and their test targets.

## Decisions

- **One `WorkspaceJails` port, not the registry and the provisioner side by side.** `SplitSessions` always uses them
  together: provision, map the error, insert. Behind one port, `sandbox_error_to_status` needs no new home. Rejected:
  - moving that function to the api: it is a mapping, and an api holds no behaviour;
  - a library part for it: it names `SandboxError`, which is in `tddy-sandbox/api`, and a library may not depend on an
    interface;
  - returning `Status` from `WorkspaceSandboxProvisioner`: `JailRelaunch` reports the error's own text to an agent, and
    that text would change.
- **The provisioner trait still moves,** because `tddy-daemon-rpc`'s suites install their own through
  `with_workspace_sandbox_provisioner`.
- **`HostWorkspaceJails` is in `tddy-daemon-sandbox`,** beside the registry it wraps. `tddy-session-lifecycle` builds it:
  that crate keeps P290 and already owns both parts, and n81 moves the construction with the rest.
- **`JailRelaunch` and `LaunchSessions` keep the registry.** They are under P14. `JailRelaunch` inserts a jail it built
  itself, which this port does not offer; n78 decides that.
- **The moved names are not re-exported at their old path.** This is why step 5 exists; it is import lines only.
- **Contract self-review:** every use in the callers of P132 and P322 has a line in step 3 or 4, and each is in the api
  after step 1. `tddy-daemon-rpc` also reaches `sandbox_session` through `tddy-session-lifecycle`'s re-export, in
  `project_home_terminal_keys_acceptance`; that is P146's edge (n86) and does not hold P132. Neither row cascades. Nothing
  was built.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P132.json` and `P322.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
