# flat-t4 n75b: agent launch is given what settles an SSH key (#flat-t4 75b)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- Agent launch settles SSH keys through the port `KeySettler`, which `tddy-ssh-key/api` has and nothing implements or uses yet.
- `tddy-ssh-key` implements it; the daemon gives it to the session host, which gives it to agent launch.
- `tddy-agent-launch` names `tddy-ssh-key/api` and the library `tddy-ssh-key/login-run` only, its tests included.
- The wired daemon behaves as before: the same checks, prompts, loads, refusals and statuses.

## Rows cut

| Row | From | To |
|---|---|---|
| P31 | `tddy-agent-launch` | `tddy-ssh-key` |

**P13** (`tddy-agent-launch` → `tddy-daemon-kernel`) stays. See _What is left of node 75_.

## Every use, on `2236859fb`

Under `packages/tddy-agent-launch/src`.

**The five that run the loader:**

| Place | Calls | Gets the port from |
|---|---|---|
| `clone_planner.rs:207` `settle_the_key` | `settle_key_for_ssh_host` | a field, filled in `for_launch` |
| `session_ssh_key.rs:76` `SessionSshKeyHandler` | the same | a public field |
| `target_ssh_key.rs:62` `TargetSshKeyHandler` | the same | a public field |
| `target_connection_key.rs:36` `settle_the_connection_key` | the same | a parameter |
| `target_start_agent.rs:179` `settle_the_resumed_git_key_on_the_target`, `:325` `settle_the_start_git_key` | `settle_git_key` | a parameter; `self` |

**Types, path only** (to `tddy_ssh_key_api::api`): the five above, `launch_ports.rs:35`, `:383-409`, `opencode_cli_spawn/resume.rs`, `session_vault_settle.rs:27`, `start_key_unlock.rs:19`,
`start_vault_unlock.rs:24`, `:91`, `:121-123`, `svc_resume_session.rs:144-157`, `target_start_agent/tests.rs`.

**The library part, path only**: `lib.rs:175` `use tddy_ssh_key::login_run` becomes `use tddy_ssh_key_login_run as login_run`; `remote_agent_launch.rs:203` re-exports it in the crate, unchanged.

**Tests**: the unit test `target_start_agent/tests.rs:370-388` runs `settle_git_key`; five suites under `tests/`, § 4.

`BUILD.bazel:53` becomes `//packages/tddy-ssh-key/api:api` and `//packages/tddy-ssh-key/login-run:tddy-ssh-key-login-run`. `Cargo.toml` keeps `tddy-ssh-key`, as the interface has no Cargo package
of its own, and gains `tddy-ssh-key-login-run`.

## Boundaries

- No new package, no new part, no external crate new to the workspace, no allowlist row added, no stub.
- Edge lost: P31. Edges gained: agent launch to the interface and the library part. `tddy-session-lifecycle` has the interface already; its parts `whole/{worktree-tests, wiring-tests, tools-cli-tests}`
  name `tddy-ssh-key` where a suite needs the real loader.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, and the ssh and Coder protocols. `tddy-session-driver` and `tddy-daemon` (`settling_git_key_gate.rs`) keep calling the loader
  directly: neither has a row for it.

## Placement

**Streak:** `#flat-t4`, node 75, slice b (P34 was slice a, in #1732)
**Unit:** standalone, one PR
**Base:** `master`, once #1720 has landed. Until then this branch sits on #1720's head, `2236859fb`. See _Decisions_ 1
**Branch:** `feature/flat-t4/agent-launch-key-settler`

## Dependencies

**Needs #1720 (n24c):** the wiring part `tddy-agent-launch/whole/wiring-tests`, the askpass ports in `LaunchSessions`, and `InstalledAgentSockets` in the same functions are its work.

| PR | Overlap |
|---|---|
| #1733 (n24d) | **Build after it.** `handler_state.rs`, `svc_session_identity_wiring.rs:147` (the `SessionSshKeyHandler` literal), `svc_host_groups.rs`, `mount_host.rs`. It rewrites the lines just above these |
| #1732 (n85a), #1724 | `tddy-agent-launch/{BUILD.bazel, Cargo.toml}`, `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`. Each adds a field beside others. Any order |
| #1736 (engine session) | `tests/start_key_unlock_acceptance.rs`, which moves here; `start_cancel_acceptance.rs`. **Let it land first** |
| #1728 (n45b) | `svc_host_groups.rs`, and suites that build a host. Any order |
| #1718, #1730, n85b, n24e | none in these files |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P31.json` is deleted.
- [x] `//tools/flat-dependencies:all`: `guard_test` fails on exactly this edge (1 of its 65 tests); the other three targets pass.
- No stubs are pushed.

## Plan

### 1. The port and what fills it

The port is there, in `packages/tddy-ssh-key/api/settler.rs`, and does not change:

```rust
#[async_trait]
pub trait KeySettler: Send + Sync {
    async fn settle_key(
        &self,
        shell: &dyn RemoteShell,
        destination: &SshDestination,
        prompting: KeyPrompting<'_>,
        loading: &KeyLoading,
    ) -> Result<GitKey, KeyRefusal>;
}
```

`packages/tddy-ssh-key/src/settle.rs` gains a unit struct, `pub struct SshKeyLoader;`, whose `settle_key` calls `settle_key_for_ssh_host`. Both free functions stay, for their other callers.

### 2. Agent launch

```rust
pub struct LaunchSessions   { pub key_settler: Arc<dyn KeySettler>, /* … */ }
pub struct SessionSshKeyHandler { pub key_settler: Arc<dyn KeySettler>, /* … */ }
pub struct TargetSshKeyHandler  { pub key_settler: Arc<dyn KeySettler>, /* … */ }
pub struct OwnSessionSshKeyDeps { pub key_settler: Arc<dyn KeySettler>, /* … */ }

pub async fn settle_the_connection_key(
    settler: &dyn KeySettler,
    host_shell: &dyn RemoteShell,
    target: &SshShell,
    prompting: KeyPrompting<'_>,
    loading: &KeyLoading,
) -> Result<(), Status>;
```

- `settle_git_key` is two lines over `settle_key_for_ssh_host`: a URL not reached over SSH is settled at once. In agent launch it becomes a private function of `target_start_agent.rs`, with
  `SshDestination::of_git_url(url)`; `None` is `Ok(())`, as both callers drop the `GitKey`.
- `ClonePlanner` gets the field in `for_launch`. `ClonePlanner::new` has six parameters with it; clippy's limit is seven.
- `settle_the_resumed_git_key_on_the_target` gets `settler: &dyn KeySettler` first; its caller is `opencode_cli_spawn/resume.rs:157`.

### 3. The host and the daemon

- `tddy-session-lifecycle`: a builder in `svc_askpass_wiring.rs`, `pub fn with_key_settler(self, settler: Arc<dyn KeySettler>) -> Self`, and `installs.key_settler`. `HostAssembly` cannot carry it:
  it is in a contract crate, which may not name an interface.
- A host given none holds a private `NoKeySettler`, which answers `KeyRefusal::Unreachable { shell: shell.address(), reason: "this host was given nothing that settles SSH keys".to_string() }`.
- `handler_state.rs:367`, the one place that builds a `LaunchSessions`, and `svc_session_identity_wiring.rs:148` read it.
- `tddy-daemon/src/runtime/mount_host.rs:423` adds `.with_key_settler(Arc::new(tddy_ssh_key::SshKeyLoader))`.

### 4. Tests

To `packages/tddy-agent-launch/whole/wiring-tests/tests/`, whole files, 32 tests. They run the real loader:

| Item | Tests | Engine-able |
|---|---|---|
| `start_key_unlock_acceptance.rs` | 3 | **yes** |
| `target_git_key_acceptance.rs` | 10 | **no**: `mod target_login_support`, E0583 |
| `target_key_passphrase_acceptance.rs` | 10 | **no**: same |
| `target_agent_git_ssh_acceptance.rs` | 4 | **no**: same |
| `target_connection_key_acceptance.rs` | 5 | **no**: same |
| `target_login_support/mod.rs` | | **no**: a fixture. It moves with them; no other suite uses it |

- All but the first are a hand move (operator, 2027-01-02). Two files gain the new field or parameter; the others change no line.
- `target_connection_key_acceptance` is in `nonhermetic_tests` (`host-tools`), and finds `tddy-askpass` with `workspace_bin`. The wiring part has both already; the entries of agent launch's
  `BUILD.bazel` (`:96-111`) go with it.
- The suites already in the part that build a handler gain the field: `tests/agent_git_ssh_acceptance.rs:107`, `tests/support/rig.rs:339`, `tests/local_own_session_ssh_key.rs`.
- The unit test `a_session_that_forwards_the_operators_agent_is_not_asked_about_its_key` only calls the loader. It moves, by name, to `tddy-ssh-key/tests/settle_key.rs`, beside `:170`, which checks the same for `settle_key_for_ssh_host`.
- Lists in `bazel/acceptance/` that name the five: `agent-launch`, `flat-api-{remote-shell-api, service-interface}`, `flat-deps-{fs-agent-launch, git-program-callers, metrics-automations-contract, stdio-contract}`,
  `flat-ports-{changeset-format, discovery-ports, sandbox-ports}`.

**Hosts built by other suites.** A missing settler fails at run time, not at compile time. It is reached by a start that clones over SSH, and by a start or resume on an ssh target:

| Suite | Gets |
|---|---|
| `tddy-session-lifecycle/whole/worktree-tests/tests/target_git_key_session_acceptance.rs` | the real loader: it asserts its refusals |
| `tddy-session-lifecycle/whole/worktree-tests/tests/{close_target_session, remote_hooks_session_acceptance, remote_target_session_acceptance, ssh_exec_start_acceptance, start_cancel_acceptance}.rs` | the real loader |
| `tddy-session-lifecycle/whole/wiring-tests/tests/host_launch_one_call_start_acceptance.rs`, `whole/tools-cli-tests/tests/cli_spec_features_acceptance.rs`, `tests/derived_host_support/mod.rs` | the real loader (wiring parts only) |
| `tddy-session-lifecycle/tests/start_task_log_acceptance.rs` (`:443`, a clone from an address nothing answers) | a double that answers `GitKey::NotOverSsh`, so the start still waits in its clone |

`cli_harness_support::session_host` builds most of these hosts, so the settler becomes an argument there or is added by the suite. The builder runs every suite that names an ssh target or an ssh URL, in
`tddy-session-lifecycle`, `tddy-daemon-rpc` and `tddy-daemon`. Add one test that a host given none refuses by name.

## Where a seam changes behaviour

| Seam | Before | Now |
|---|---|---|
| a host given no settler | ran the loader | `UNAVAILABLE: this host was given nothing that settles SSH keys` |

The daemon gives it, so this is not reached there. No other text changes.

## What is left of node 75

**P13** is about 60 source files and four separate seams. It is a PR of its own, 75c, about 4/5:

| Use | How it goes |
|---|---|
| Path only: `config` (the library part), `daemon_identity`, `peer_calls`, `peer_forwarding`, `session_notification`, `live_sessions`, `RpcActivity`, `SessionUserResolver`, `now_unix_ms`, `trim_to_option` | the kernel's interface or its library |
| `privilege_drop`, `home_dir_for_user` | the library part `tddy-daemon-kernel/privilege` |
| `OsUserDirs` (16 uses), `sessions_base_for_user` (21), `projects_path_for_user` (5), `repos_base_for_user` | `Arc<dyn UserDirs>` on `LaunchSessions`; several are in free functions, which gain a parameter |
| `AgentActivityHub` | `Arc<dyn AgentActivity>`, which is there |
| `AgentToolSockets` in `launch_ports.rs`, `host_session_socket.rs` | `AgentToolSocketBinder`, which is there, plus a way to register a `UserScopedService` and an async bind |
| `owner_socket::bind_owner_only_on` in `host_session_socket.rs:216` | a port, or the module of the host's own sockets moves |
| `os_user_resolution::resolve_os_user` | reads the configuration and a resolver only; to the library part |

It should follow this PR and #1732, which edit `launch_ports.rs` too.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **This sits on #1720, not on #1732.** #1720 rewrites `clone_planner.rs`, `target_ssh_key.rs` and `target_start_agent.rs`, and moves three of the suites that run the loader to a part #1732 does not
   have. On #1732 that work would be done twice. What it shares with #1732 is one field and two manifest lines.
2. **P31 alone, not with P13.** Together they are 5/5 and about 90 files. They share no seam.
3. **The existing port is used as it is.** `settle_git_key` is not added to it: it is a test of the URL, and an interface holds no behaviour.
4. **A refusing settler, not an `Option`.** One named refusal instead of a check at five places. It is not a fallback: it settles nothing.
5. **Self-review of the contract against this changeset:** the one deleted row is the one the plan cuts.

## Green wave

After #1720, #1733 and #1736. Can be built beside n85b and n24e.
