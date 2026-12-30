# flat-t4 UP: running a program as another OS user behind tddy-spawn's api (#flat-t4 29)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- New `packages/tddy-spawn/api` (`tddy_spawn_api`): two ports, `UserProcesses` (run a program as an OS user) and `UserShells` (that user's shell), and the two values a run yields.
- `tddy-spawn`'s `BackendUserRunner` implements both. `SpawnBackendChoice` and `OsUserShell` stay inside.
- `tddy-host-service` and `tddy-session-split` name the api only. `tddy-daemon` injects the runner.
- The toolchain value (`TddyToolchain`) and its pure rule move to the library `tddy-daemon-kernel-config`. The reads that feed the rule stay in `tddy-spawn`, once, and `tddy-session-split` is handed the result.

## Rows cut

P193 `tddy-host-service` -> `tddy-spawn`, P334 `tddy-session-split` -> `tddy-spawn`.

**Left out:** none.

## Boundaries

- Classes: `tddy-spawn`, `tddy-host-service`, `tddy-session-split`, `tddy-cli-sessions`, `tddy-agent-launch`, `tddy-session-lifecycle` and `tddy-daemon-rpc` are deep modules, `tddy-daemon` is wiring, `tddy-daemon-kernel-config` is a library. An `:api` needs no row in `crates.json`; no class changes.
- New edges: `tddy-host-service`, `tddy-session-split` and `tddy-cli-sessions` -> `tddy-spawn/api`; `tddy-session-split` -> `tddy-daemon-kernel/config`; `tddy-spawn/api` -> `tddy-remote-shell/contract`; `tddy-spawn/whole/wiring-tests` -> `tddy-host-service`.
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate: the api takes `std` alone.
- Size (`lines.py`, production): `tddy-spawn` 4,762, about 130 leave; `tddy-daemon-kernel/config` 1,548, about 120 arrive; `tddy-session-split` 4,183. Over the limit already: `tddy-host-service` 11,039, `tddy-agent-launch` 35,996, `tddy-session-lifecycle` 19,733, `tddy-daemon-rpc` 25,559. Each gets type and path changes, `tddy-host-service` also a refusing default of about 40 lines. Treatment: none.
- `Cargo.toml` of the two callers keeps `tddy-spawn`: an api has its Bazel form alone. The comment says so, as in `tddy-spawn` for the supervisor.

## Placement

**Streak:** `#flat-t4` — node 29
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/as-user-process-port`
**Why standalone:** its needs, #1589 and #1596, are on master.

## Dependencies

No behaviour need on an open node. Shared files:

| PR | Shared files | Order |
|---|---|---|
| #1592 (n27, draft) | `mount_host.rs`, `svc_host_builders.rs`, `harness_from_spec.rs`, `split_room_hosting_port.rs`; manifests of `tddy-session-split` and of `tddy-telegram-control/whole/wiring-tests`; root manifests | neighbouring lines; whoever lands second rebases |
| #1593 (n28, draft) | `mount_host.rs`, `svc_pr_status_for_caller.rs`, `handler_state.rs`; root manifests | the same |
| #1598 (n26, draft) | `mount_host.rs`, `svc_host_builders.rs`; manifests of `tddy-spawn`; root manifests | the same |
| #1595 (n58, draft), #1597 (n36) | none beyond root manifests | whoever lands second rebases |
| #1564 (not flat-t4) | none: it edits a suite that #1596 moved, and this node leaves that suite alone | - |

Needed by: n62 (P65), n63 (P359), n77 (P30).

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the two row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n62, n63, n77

## Plan

### 1. `tddy-spawn/api`

`BUILD.bazel`: `tddy_rust_api(crate_name = "tddy_spawn", deps = ["//packages/tddy-remote-shell/contract:tddy-remote-shell-contract"])`. `has_api = True` on the crate; `"tddy-spawn/api"` in the root `BUILD.bazel` package list.

| Module | Items, as they are today | From |
|---|---|---|
| `user_processes` | `UserRunOutput { status: i32, stdout: Vec<u8>, stderr: Vec<u8> }`, derives unchanged | `src/brokered_user_runner.rs` |
| `user_processes` | `SpawnedAsUser { resolved_program: PathBuf, child: std::process::Child, stdout: ChildStdout, stderr: ChildStderr }`, `#[cfg(unix)]` as today | `src/spawn_as_user.rs` |
| `user_processes` | the port `UserProcesses`, below | replaces `trait BrokeredUserRunner` |
| `user_shells` | the port `UserShells`, below | new |

```rust
/// Runs programs of this host as its OS users. A run that cannot happen is an `Err` naming the
/// cause, never a run as this process's own user instead.
pub trait UserProcesses: std::fmt::Debug + Send + Sync {
    /// Whether runs are brokered through `tddy-supervisor`, rather than started by this process.
    fn is_supervised(&self) -> bool;

    /// Run `program args...` as `os_user` to its end, and park the calling thread on it. It may be
    /// called from any thread, a runtime's own included.
    fn run_blocking(&self, os_user: &str, program: &Path, args: &[String]) -> Result<UserRunOutput, String>;

    /// Start `program args...` as `os_user` from this process, and hand back the running child.
    #[cfg(unix)]
    fn start_output_as_user(&self, os_user: &str, program: &Path, args: &[String]) -> Result<SpawnedAsUser, String>;

    /// Run it from this process and capture stdout. A non-zero exit is an `Err` carrying stderr.
    #[cfg(unix)]
    fn run_capture_as_user(&self, os_user: &str, program: &Path, args: &[String]) -> Result<String, String>;
}

/// Opens the shells of this host's OS users.
pub trait UserShells: std::fmt::Debug + Send + Sync {
    /// Whether the shells run through `tddy-supervisor`.
    fn is_supervised(&self) -> bool;

    /// `os_user`'s shell. Every command sees `SSH_AUTH_SOCK=<agent_socket>` when one is given.
    fn shell_for(&self, os_user: &str, agent_socket: Option<PathBuf>) -> Arc<dyn RemoteShell>;
}
```

Today's signatures: `BackendUserRunner::{is_supervised, run_blocking}` are taken over exactly. `start_output_as_user` and `run_capture_as_user` are the free functions of `spawn_as_user.rs`, which return `anyhow::Result`; both callers turn the error into its text, so the port returns that text and every message stays.

### 2. `tddy-spawn`

- `src/lib.rs` gains `pub use tddy_spawn_api::api;`, as the guide asks. No moved name is re-exported anywhere else: `spawner.rs` drops `SpawnedAsUser` from its `pub use`.
- `src/brokered_user_runner.rs`: `trait BrokeredUserRunner` goes, and its `run_as_user` becomes an inherent `pub async fn` of `BackendUserRunner`. The type implements both ports. Its inherent `is_supervised` and `run_blocking` stay, so `tddy-cli-sessions` and `tddy-daemon-rpc` keep their calls. `block_on_run` becomes private.
- `shell_for` builds `OsUserShell::new(os_user, backend, fs)` and applies `with_agent_socket`.
- `src/toolchain.rs` keeps the reads and loses the value and its rule (§ 5).

### 3. Every use the two callers make

From a grep of `tddy_spawn` over both packages, tests included; the hits not listed are comments, reworded.

**P193 `tddy-host-service`**

| Use | Goes to |
|---|---|
| `spawn_as_user::find_program_on_spawn_child_path` in `github_cli.rs`, `host_tooling.rs` (code and a test), `host_private_key.rs` (twice) | `tddy_daemon_kernel_privilege`, which defines it and is a dependency already |
| `BackendUserRunner` in `github_cli.rs`, `host_tooling.rs`, `host_private_key.rs` (a field and a builder each) | `Arc<dyn UserProcesses>`, a required constructor argument (§ 4) |
| `BackendUserRunner` in `host_tooling/subprocess.rs` (`start_probe_with_runner`, `start_brokered`) | `&Arc<dyn UserProcesses>` |
| `spawn_as_user::start_output_as_user` in `host_tooling/subprocess.rs` | `UserProcesses::start_output_as_user` |
| `spawn_as_user::run_capture_as_user` in `host_private_key.rs` | `UserProcesses::run_capture_as_user` |
| `UserRunOutput` in `subprocess.rs`, `host_private_key.rs`, `ssh_agent/brokered.rs`, `tests/{brokered_agent_probe,supervised_probes}.rs` | `api::user_processes` |
| `BrokeredUserRunner` in `ssh_agent.rs`, `ssh_agent/brokered.rs`, `tests/brokered_agent_probe.rs` | `UserProcesses` |
| `block_on_run` in `ssh_agent/brokered.rs` | `UserProcesses::run_blocking`; the local `run_as_user_blocking` goes |
| `BackendUserRunner` in the slot of `ssh_agent/brokered.rs`, `set_user_runner(runner: BackendUserRunner)` | `set_user_runner(runner: Arc<dyn UserProcesses>)` |
| `BackendUserRunner::new`, `SpawnBackendChoice::Supervisor` in one test of `host_tooling.rs` | a double of the port (§ 6) |

**P334 `tddy-session-split`** (no test uses it)

| Use | Goes to |
|---|---|
| `SpawnBackendChoice` in `service_util.rs`: the slot, `set_spawn_backend`, `supervised_spawn_backend` | the slot holds `Arc<dyn UserShells>`, set by `set_user_shells(shells: Arc<dyn UserShells>)`. `supervised_spawn_backend` has no other caller and goes |
| `OsUserShell` in `supervised_shell_for_user(fs, os_user) -> Option<OsUserShell>` | `-> Option<Arc<dyn RemoteShell>>`, in today's order: supervised, then another user, then the agent socket, then `shell_for` |
| `toolchain::toolchain(config)` in `svc_resolve_tddy_tools_path.rs` and `svc_start_sandboxed_codebase_session.rs` | a `TddyToolchain` value it is handed (§ 5) |

### 4. Callers of the changed signatures

**The three readers take the port.** `with_user_runner` goes from each, and so does the `None` that meant "start it from here".

| Constructor | Callers outside `tddy-host-service` |
|---|---|
| `GithubCli::on_spawn_child_path(fs, processes)`, `GithubCli::at(program, processes)` | `tddy-agent-launch` `session_acting_identity.rs` and its tests; `tddy-session-lifecycle` `svc_host_builders.rs`, `tests/tool_session_local_gh.rs`; `tddy-daemon` `runtime/telegram_ports.rs`; `tddy-daemon-rpc` `work_queue_tools/{tests,ops/delete_cleanup_unit_tests}.rs`, `tests/{support/mod,repoint_local_gh_token}.rs`; `tddy-telegram-control/whole/wiring-tests` `tests/{telegram_local_gh_identity,support/telegram_ports}.rs` |
| `SubprocessHostToolingProbe::for_config(config, fs, processes)`, `probing_desktops_with(remote_desktop, fs, processes)` | `tddy-daemon` `host_roster_wiring/adapters.rs`, `runtime/mount_host/host_readers.rs` |
| `SpawnedHostUserFiles::new(fs, processes)` | the same two |

- A caller that gave no runner passes `BackendUserRunner::new(SpawnBackendChoice::ForkedWorker, fs)`, which is what "none" did. All those crates depend on `tddy-spawn` already.
- `HostServiceImpl::new` keeps its signature (about 30 callers). Its two default readers get `NoUserProcesses`, a new refusing implementation in `tddy-host-service` in the shape of its `CoderNotWired`: every run is an `Err` saying that this host was given no way to run programs as another user. `mount_host.rs` replaces both readers, and no suite reads through the defaults.
- `HostRosterWiring.user_runner` in `tddy-daemon` loses its `Option`; its one builder always gives one.
- `mount_host.rs` calls `set_user_shells(user_runner.clone())` where it set the backend, and `set_user_runner(user_runner.clone())`.

**`supervised_shell_for_user` returns the port.** `&shell` becomes `shell.as_ref()`, and `Arc::new(shell)` becomes `shell`:

- `tddy-session-split`: `service_util.rs`, `as_user_project_git.rs`, `as_user_session_deletion.rs`, `workspace_session.rs`.
- `tddy-agent-launch`: `cli_agent_steps/conversation.rs` (`session_user_shell` returns the same type), `agent_session_home.rs`, `cli_session_worktree.rs`, `harness_from_spec.rs`, `opencode_cli_spawn.rs`, `opencode_cli_spawn/{harness_launch,resume}.rs`, `opencode_cli_spawn/restore_tabs/{new_tab,roster}.rs`, `start_cut_branch.rs`, `supervised_signal.rs`, `supervised_start_checks.rs`, `svc_pr_status_for_caller.rs`, `svc_{start,resume}_sandboxed_cli_harness_session.rs`.
- `tddy-session-lifecycle`: `svc_close_session.rs`, `svc_close_session/{conversation_worktrees,worktree_reads}.rs`, `svc_terminal_ports/recorded_tabs.rs`.

**`UserRunOutput` moves**, so `tddy-cli-sessions` `src/tmux.rs` and `tests/tmux_brokered_output.rs` name the api. P65 stands.

### 5. The toolchain lookup

**The value and the rule** go to `packages/tddy-daemon-kernel/config/src/toolchain.rs`, with the seven unit tests. Nothing in it reads the process or the disk by itself:

- `ToolchainSource`, `ToolchainBinaryMissing`, `TddyToolchain` with `dir`, `source` and `describe`, unchanged.
- `TddyToolchain::resolve_from(env_dir: Option<&str>, configured_dir: Option<&str>, exe_dir: Option<&Path>, cwd: &Path) -> Self`, unchanged: it is pure today.
- `TddyToolchain::binary(&self, fs: &dyn Fs, name: &str) -> Result<PathBuf, ToolchainBinaryMissing>`. It asks `fs.metadata_follow` where it calls `Path::is_file` today, so a symlinked binary still counts.

**The reads** stay in `packages/tddy-spawn/src/toolchain.rs`, the one place that has them:

- `TOOLCHAIN_DIR_ENV`.
- `toolchain_of_this_process(configured_dir: Option<&str>) -> TddyToolchain`, today's `TddyToolchain::resolve`: the variable, `current_exe` with `deps` folded, `current_dir`.
- `toolchain(config: &DaemonConfig) -> TddyToolchain`, unchanged. `clone_helper_path` in `supervisor_spawn.rs` takes the `fs` its caller holds.

**`tddy-session-split` is handed the value:**

| Takes it | Given by |
|---|---|
| `SplitSessions.toolchain: TddyToolchain`, a new field | `tddy-session-lifecycle` `handler_state.rs` (`split_sessions`, built per call, so the reads happen as often as today); `tests/split_room_hosting_port.rs`, with `resolve_from` over its temporary directory |
| `CodingAgentToolHost.{toolchain: TddyToolchain, fs: Arc<dyn Fs>}`, new fields | `tddy-session-lifecycle` `coding_agent_launcher.rs`, its one builder. The directory is then settled when the launcher is built; the binary is still looked for at each call |
| `resolve_tddy_tools_path(fs: &dyn Fs, toolchain: &TddyToolchain) -> Result<PathBuf, Status>`, today `(config: &DaemonConfig)` | `tddy-agent-launch` `project_home_launch.rs`; `tddy-daemon-rpc` `catalog/ports.rs` |

Each giver calls `tddy_spawn::toolchain::toolchain(config)`. The three crates depend on `tddy-spawn` already (P30, P148, P308), so no edge is added. The comment in the kernel's `config.rs` and the crate docs of the library, which place the whole resolver elsewhere, are corrected.

### 6. Tests

| Test | What happens |
|---|---|
| `tddy-host-service` `tests/github_cli_environment.rs` | moves to `tddy-spawn/whole/wiring-tests/tests`: it pins that the real runner strips the daemon's GitHub tokens. It stays alone in its binary, since it sets process-wide variables |
| `ssh_agent/brokered.rs`: the two tests that probe from an async task, on a multi-thread and on a current-thread runtime | move to `tddy-spawn` `src/brokered_user_runner.rs` and drive `block_on_run`, whose behaviour they pin |
| `host_tooling.rs` `a_tooling_probe_runs_through_the_brokered_runner` | stays, with an in-file double that is supervised, refuses each run and fails the test if a program is started directly |
| the other `host_tooling.rs` tests that probe, and `github_cli_unit_tests.rs` | stay, over a new `#[cfg(test)]` double that starts the program with `std::process::Command` as the test's own user. The timeout test still kills and reaps a real child |
| `tests/brokered_agent_probe.rs` | its stub implements `UserProcesses` |
| `tddy-spawn` `tests/brokered_user_runner.rs` | drops the trait import |

New: `tddy-session-split/tests/supervised_shell_for_user.rs`, alone in its binary because it fills the process slot: a supervised double opens a shell for another user and none for the test's own. In `tddy-spawn`: `shell_for` answers a shell addressed `os-user:<name>`.

### 7. Gates

Guard; `-Dwarnings` builds and tests of `tddy-spawn`, its api and its `whole/wiring-tests`, `tddy-host-service`, `tddy-session-split`, `tddy-cli-sessions`, `tddy-daemon-kernel/config`. Builds of the libraries and of the edited suites of `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc` (its `tests/support/mod.rs` is in most suites, so in batches), `tddy-telegram-control/whole/wiring-tests`, `tddy-daemon`. The rest is CI's.

## Decisions

- **The port hides `SpawnBackendChoice`.** Rejected: the enum as an api value. A caller would still have to match on it and name `OsUserShell` or the runner to act on it, so both would follow into the api, and they do I/O.
- **Two ports, one implementation.** `tddy-host-service` runs programs and `tddy-session-split` opens shells; neither uses the other half, and a double of one need not fake the other. Cost: `is_supervised` appears in both.
- **`is_supervised` stays visible.** Hiding it means one `start` for both kinds of run, which moves the probe's pipes, deadline and kill into `tddy-spawn` and changes messages the probes show. That is a redesign, not a cut.
- **`SpawnedAsUser` in the api carries a live `Child`.** The deadline belongs to the caller, so it needs the handle that ends the process. It is a value the caller owns, as `OwnedFd` is in `tddy-supervisor/api`.
- **The ports are synchronous, and `block_on_run` goes behind them.** Every use in both callers is synchronous, and a function that builds a runtime may not stand in an api.
- **The runner is a constructor argument of the readers, not a process slot.** A missing one is then a compile error. Rejected: a slot as in #1596, which would make about ten suites of other crates fail at run time until each installs it. `HostServiceImpl::new` is the exception, with a default that refuses by name.
- **The two slots that exist stay** (`ssh_agent::set_user_runner`, `service_util`'s). An empty one reads as "not supervised", as today. Rejected: an error, because dozens of suites start sessions on an unsupervised host and install neither. `tddy-daemon` fills both unconditionally.
- **The toolchain's value and pure rule go to a library; its reads do not (decided by the coordinator).** A library does no I/O, and the reads `tddy-daemon-kernel-config` already has are no reason to add more. Handing the value in needs no port, no slot and no second copy of the reads, and costs the suites one fixture (`split_room_hosting_port.rs`). Rejected: a port that the daemon installs once, which every suite that starts a session would have to install as well; and reads inside `tddy-session-split`, a second copy of `tddy-spawn`'s.
- **Whether a binary exists is asked of the `Fs` port.** Production and every suite that starts a session use the disk, so the answer does not change. A suite that gave such a host an in-memory filesystem would have to place `tddy-tools` in it.
- **`tddy-daemon` keeps reaching `service_util` through `tddy-session-lifecycle`'s re-export.** The path exists today; n81 owns those re-exports.
- **Observed, not changed: a Telegram start asks `gh` directly even on a supervised host.** `telegram_ports.rs` gives `GithubCli` no runner today, and this node keeps that. Follow-up for the owner of that file: pass the daemon's runner.
- **For later nodes:** n62 adds `run_output_as_user` to `UserProcesses` when it needs it, and n77 finds `UserShells::shell_for` ready for its `OsUserShell` uses. The nodes that cut P30, P148 and P308 have the toolchain value come from `tddy-daemon`, which may do the reads through `tddy-spawn`. When P30, P148 and P308 are cut, the `GithubCli` suites of those crates need a double of the port that several crates can share. A library for tests may not depend on an api, so the traits would then move to a `tddy-spawn/contract`.
- **Built as planned (`/green`).** The one addition beyond the plan: `tddy-session-split`'s manifest names `tddy-daemon-kernel-config`, the crate `TddyToolchain` now comes from.
- **Tests are left to CI.** Operator rule for this stage: no test target was run locally except `//tools/flat-dependencies:all` (4 of 4 pass). The changed packages and the edited callers were built with `-Dwarnings`, test targets included. The full-repo compile is pending: it passes the output cap, and a decision on it is open.
