# flat-t4 n24d: the session host names the host service's interface (#flat-t4 24d)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `DaemonSessionHost` is given its host `gh`, its askpass endpoint and its ssh-agent lookup by their ports. It builds none of them.
- `tddy-session-lifecycle` names `tddy-host-service/api` only, its tests included. Suites that need the real host service run in its wiring parts.
- The daemon builds the `gh` it used to get by default, from the same arguments.
- The wired daemon behaves as before. No RPC, no message on the wire and no file on disk changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P295 | `tddy-session-lifecycle` | `tddy-host-service` |

P138 (`tddy-daemon-rpc`, node 24e) stays. See _Decisions_ 1.

## Every use, on `2236859fb`

Under `packages/tddy-session-lifecycle/src`, in `connection_service/` unless a path is given:

| Place | Use | Goes to |
|---|---|---|
| `../connection_service.rs:131`, `handler_state.rs:139` | the field and getter `GithubCli` | the port, § 1 |
| `svc_host_builders.rs:119` | builds `GithubCli::on_spawn_child_path(fs, user_runner)` | the daemon, § 1 |
| `svc_host_builders/svc_credential_builders.rs:43` | `with_github_cli(GithubCli)` | the port, § 1 |
| `svc_session_identity_wiring.rs:50`, `:61` | hands the `gh` to `SessionAccountAccess` | the port, § 1 |
| `svc_trunk_watch_wiring.rs:172`, `:190`, `:274` | `HostGh` calls `GithubCli::api_with_headers` | the port, which gains the method, § 1 |
| `svc_askpass_wiring.rs:13`, `svc_host_groups.rs:222` | `AskpassEndpoint` | `OperatorAskers`, § 2 |
| `handler_state.rs:387`, `svc_session_identity_wiring.rs:122`, `svc_session_vault_settle_wiring.rs:36` | read it | § 2 |
| `svc_session_identity_wiring.rs:3`, `:132` | `WellKnownAgentSockets::new(fs).socket_for(os_user)` | `service_util::InstalledAgentSockets`, § 3 |
| `handler_state.rs:154`, `svc_credential_builders.rs:52`, `svc_host_groups.rs:60` | `coder_workspaces::CoderCredentialSource` | the interface, path only |
| `svc_host_builders.rs:7`, `svc_list_exec_tools_wiring.rs:10` | `PeerRouting` | the interface, path only |
| `svc_resolve_os_user.rs:4` | `PeerForwarding` | the interface, path only |
| `../passphrase_notices.rs:30` | `host_prompts` | the interface, path only |
| `../lib.rs:57` | re-export `peer_routing` | re-pointed to the interface, § 4 |
| `../lib.rs:61` | re-exports 13 modules | deleted, § 4 |
| `../test_util.rs:615` | `HostServiceImpl::new` in `wait_until_peer_discovered` | the daemon's tests, § 5 |

`BUILD.bazel:34` becomes `//packages/tddy-host-service/api:api`. `Cargo.toml` keeps `tddy-host-service`: the interface has no Cargo package of its own.

## Boundaries

- No new package, no new part, no external crate new to the workspace, no allowlist row added, no stub.
- Edge lost: P295. Edges gained, all to `tddy-host-service/api`: `tddy-session-lifecycle`, `tddy-daemon-rpc`, and the tests-only lifecycle parts
  `whole/{wiring-tests, worktree-tests, tools-cli-tests}`.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, and the Coder protocol. `CoderCredentialSource` changes its path only.

## Placement

**Streak:** `#flat-t4`, node 24, slice d
**Unit:** standalone, one PR
**Base:** `master`, once #1720 has landed. Until then this branch sits on #1720's head, `2236859fb`. #1719 has landed
**Branch:** `feature/flat-t4/lifecycle-host-service`

## Dependencies

**Needs #1720 (n24c):** `HostGithubCli`, `OperatorAskers` and the Coder ports in the interface are its work. Do not build them here.

| PR | Overlap |
|---|---|
| #1724 (n79), with #1717 (n84a) | **Build after it if it lands first; either order works.** `connection_service.rs`, `handler_state.rs`, `svc_host_builders.rs`, `svc_host_groups.rs`, `svc_list_exec_tools_wiring.rs`, `lib.rs`, `test_util.rs`; `mount_host.rs`; `tests/tool_session_local_gh.rs`, which this moves; the cross-host suites of `tddy-daemon/tests` |
| n85a (`feature/flat-t4/exec-tool-ports`) | `handler_state.rs`. Any order |
| #1687 (n46b) | `svc_host_builders.rs`, `mount_host.rs`, host-building suites. Any order |
| #1708 (queue-truth) | `svc_trunk_watch_wiring.rs`, `tddy-daemon/src/runtime/mount.rs`. Any order |
| #1707 (queue-truth) | `svc_list_exec_tools_wiring.rs`, `tddy-daemon/src/runtime/mount.rs`; `tddy-daemon-rpc`: `exec_tool.rs`, `work_queue_tools.rs`, `stack_tools.rs`. Any order |
| #1718 (n84b) | `tddy-daemon-rpc`: `exec_tool.rs`, `work_queue.rs` and the git tools. Path edits. Any order |
| #1728 (n45b) | The same host builders, once it is built. Any order |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P295.json` is deleted.
- [x] `//tools/flat-dependencies:all` with it deleted: `guard_test` fails on exactly this edge (1 of its 65 tests); the other three targets pass.
- No stubs are pushed.

## Plan

### 1. The host's `gh`

`HostGithubCli` (`packages/tddy-host-service/api/github_cli.rs`) gains the method the trunk watch asks with, its signature copied from `GithubCli`:

```rust
/// `gh api -i <path>` asked as `os_user`, with `If-None-Match: <etag>` when given.
fn api_with_headers(
    &self,
    os_user: &str,
    hostname: &str,
    path: &str,
    if_none_match: Option<&str>,
) -> Result<(String, i32), GithubCliRefusal>;
```

and, in the same file, `impl<T: HostGithubCli + ?Sized> HostGithubCli for Arc<T>`, so a shared port can be given to `SessionAccountAccess::with_github_cli(impl HostGithubCli + 'static)`.
Its implementers are `GithubCli` (`src/github_cli.rs:70`, by delegation) and the double in `tddy-agent-launch/src/session_acting_identity_tests.rs:677`.

On the host:

```rust
pub fn with_github_cli(self, github_cli: impl HostGithubCli + 'static) -> Self;
pub fn github_cli(&self) -> Arc<dyn HostGithubCli>;
```

- The field is `Arc<dyn HostGithubCli>`. `DaemonSessionHost::new` fills it with a private `NoHostGithubCli`, every answer of which is
  `GithubCliRefusal::Failed("this host was given no gh".to_string())`.
- `HostAssembly` cannot carry it: it is in a contract crate, which may not name an interface. So it goes through the builder.
- `HostGh` keeps its `format!("{refusal:?}")`; the refusal type is the same.
- `svc_host_builders.rs` still builds `user_runner`, which tmux uses.
- `tddy-daemon/src/runtime/mount_host.rs:538` adds `.with_github_cli(GithubCli::on_spawn_child_path(fs, runner))`, with the same `BackendUserRunner::new(options.spawn_backend.clone(), fs)`
  over `DiskFs` that the constructor made.
- `tddy-daemon-rpc` takes the getter's type in its eight `github_cli` fields: `exec_tool.rs:139`, `project_home/daemon_home.rs:83`, `work_item_git_tools.rs:343`,
  `work_item_git_tools/git_work.rs:83`, `work_queue_tools/{github.rs:34, stack_tools.rs:72}`, `work_queue.rs:67`, `work_queue/land.rs:82`; and `&dyn HostGithubCli` in the three
  functions at `git_work.rs:134`, `:154`, `:171`. `local_gh_github_token` takes `&dyn` already. Its two unit tests that build a `GithubCli` wrap it in an `Arc`. `forked_gh` stays.

### 2. Askpass

`installs.askpass` becomes `Option<OperatorAskers>` (`tddy_agent_launch::launch_ports`), and the builder takes the two ports:

```rust
pub fn with_askpass_endpoint(
    self,
    endpoint: Arc<impl OperatorPassphrase + VaultPassphraseAsker + 'static>,
) -> Self;
```

Its callers do not change. `handler_state.rs:387` clones it; the ssh-key handler takes `.key`; the vault settle takes `.vault`.

### 3. The ssh-agent lookup

`svc_session_identity_wiring.rs:132` asks `InstalledAgentSockets`, which #1719 added. The daemon installs `WellKnownAgentSockets` over `DiskFs` there
(`mount_host.rs:147`), which is what this line builds today.

### 4. The re-exports of `lib.rs`

- The 13 modules at `:61` go. Callers outside the crate, all in `tddy-daemon/src/runtime`, name `tddy_host_service` directly: `identity.rs`, `mount.rs`, `mount_accounts.rs`,
  `mount_host/git_key_gate.rs`, `mount_host/open_shared.rs` (17 uses). Inside: `handler_state.rs:30` and `test_util.rs:352`, for `multi_host`.
- `tddy_session_lifecycle::peer_routing` has 112 uses in 109 files of six packages, nearly all tests. The line stays and names the interface:
  `pub use tddy_host_service_api::api::peer_routing;`. It is not new, and nothing in this PR moved behind it. See _Decisions_ 4.

### 5. Tests

| Item | Engine-able | Change |
|---|---|---|
| `tests/passphrase_notices_acceptance.rs` → `whole/wiring-tests/tests/` | yes | whole file. Needs `InMemoryHostPromptRegistry`, `AskpassEndpoint`, `FileHostKeypair`. It imports with grouped `use`, but of `tddy_host_service`, not of its own crate's moved items; if the engine refuses, by hand |
| `tests/tool_session_local_gh.rs` → `whole/wiring-tests/tests/` | yes, same note | whole file. Needs `GithubCli::at`. Unix only, hermetic |
| `test_util::wait_until_peer_discovered` → `packages/tddy-daemon/tests/peer_discovery/mod.rs` | **no**, cross-crate item | reads `service.fs()` in place of the field. Used by five suites only: `{remote_managed_worktree, session_attach, session_room}_cross_host_acceptance`, `split_session_resume_acceptance`, `staging_forwarding_acceptance` |
| `tests/cli_harness_support/mod.rs:23`, `tests/start_task_log_acceptance.rs:20` | edit | `AgentSocketResolver` from the interface |
| `tests/tmux_agent_support/mod.rs:247` | edit | `LocalOnlyEligibleDaemonSource` from the interface |
| `tests/workspace_seed_admission_integration.rs:32` | edit | `multi_host` types from the interface |
| `tests/derived_host_support/mod.rs` | none | only wiring parts compile it; it keeps `HostServiceImpl` |

Everything else is an edit by hand. Hand moves (operator, 2027-01-02) unless the one engine lane takes the two files.

To check while building: a suite that reaches the host's `gh` without giving one. On this head the suites that build a `gh` stub all pass it through `with_github_cli`.
Add one test that a host given none refuses by name.

## Where a seam changes behaviour

| Seam | Before | Now |
|---|---|---|
| a host given no `gh` | ran the `gh` on the spawned child's `PATH` | `gh could not answer: this host was given no gh`. A Local gh session still starts, without an identity, as it does when `gh` is logged out |
| a process that installed no agent lookup | looked the socket up itself | logs `… gets no agent socket for <user>: no ssh-agent lookup is installed in this process`, and the handler has no socket |

The daemon installs both, so neither is reached there. No other error text changes.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **P138 (24e) is left out.** It is about 18 files of `tddy-daemon-rpc`, and needs a new port in place of its `OnceLock<Arc<HostServiceImpl>>` (`attach_host_service`).
   In one PR with this it would be 4/5 or more, on files four open PRs edit. The `gh` fields changed here are a part of it already done.
2. **A refusing `gh`, not an `Option`.** Alternative: `Option` with a check at each of five readers. One named refusal is the same answer everywhere. It is not a fallback: it runs nothing.
3. **The process-wide agent lookup of #1719 is used**, not a second one on the host. Agent launch reads that one for the same sessions.
4. **`peer_routing` is re-pointed, not dropped.** Dropping it is a path edit in 109 files and cuts nothing. Alternative: a script, in a PR of its own.
5. **Self-review of the contract against this changeset:** the one deleted row is the one the plan cuts; P138 is not deleted.

## Green wave

After #1720. Can be built beside n85a. 24e follows it.
