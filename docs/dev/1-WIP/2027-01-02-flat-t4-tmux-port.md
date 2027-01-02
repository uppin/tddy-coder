# flat-t4 n71c: the session host is given its users' tmux (#flat-t4 71c)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-cli-sessions` gets a port for the tmux of this host's OS users, `UserTmux`. The session host makes its tmux calls through it, and no longer calls the functions of `tddy_cli_sessions::tmux`.
- The program that builds the host installs what runs tmux. `DaemonSessionHost::new` no longer sets a process-wide runner.
- The values that both sides name (`TmuxLocation` and its types, `TmuxError`, `ProcessStart`) go to the interface. The three rules that name a tmux session go to a library part.
- The wired daemon behaves as before: the same tmux argv, users, refusals, probes and logs, except for one text that only a panic produces (_Decisions_ 6).

## Rows cut

None. **P282** (`tddy-session-lifecycle` → `tddy-cli-sessions`) is cut by 71d, when the host also takes its manager through a port (71b). This PR is one of the parts #1745 split off it.

## Every use in `tddy-session-lifecycle`, on `fa0df7261`

Paths are under `src/connection_service/` unless they start with `src/`.

| Place | Uses | Becomes |
|---|---|---|
| `svc_host_builders.rs:81-86` | `BackendUserRunner`, `tmux::set_user_runner` | gone; `tddy-daemon` does it |
| `svc_terminal_ports/tmux_host.rs:13`, `:24`, `:38` | `list_tmux_sessions_with_runner`, a runner of its own | `UserTmux::list`; the field `user_runner` becomes `user_tmux` |
| `svc_terminal_ports.rs:177-188` `session_tmux` | `BackendUserRunner` | `Arc::clone(&self.user_tmux)` |
| `svc_terminal_ports/session_tabs.rs:9`, `:126`, `:160` `local_tmux_survives`; `svc_close_session/close_tabs.rs:13`, `:174` | `tmux_session_lives` | `UserTmux::lives`; the function takes `&dyn UserTmux` |
| `svc_terminal_ports/recorded_tabs.rs:16-20` | | |
| - `:141`, `:165`, `:238` | `ensure_reachable_here` | `UserTmux::ensure_reachable` |
| - `:150`, `:182` | `tmux_attach_argv(&tmux_binary(), …)` | `UserTmux::attach_argv` |
| - `:172` | `ensure_tmux_new_tab_session` | `UserTmux::ensure_session` |
| - `:248-259` | `AgentTmuxStart { … }.start(shell)` | `UserTmux::start_agent` |
| - `:275` | `kill_tmux_session_logged` | `UserTmux::kill`, and the same warning written here |
| - `:374` | `kill_tmux_session` | `UserTmux::kill` |
| `svc_reattach_live_tmux_tabs.rs:13`, `:371` | `tmux_session_alive` | `UserTmux::lives`; an error is logged with the same text and reads as gone |
| `svc_reattach_live_tmux_tabs.rs:260`, `target_chains.rs:11`, `:110`, `recorded_tabs.rs:164`, `:246`, `target_tmux_tabs.rs:23`, `:43`, `:130` | the three name functions | the library part |
| `target_chains.rs:12`, `:37`, `:49`, `target_tmux_tabs.rs:148` | `tmux_location::SharedTmuxLocation` | the interface's |
| `src/terminal_session_adapter/session_process_roots.rs:59` | `process_start::process_start` | `UserTmux::pane_process_start` |
| `src/test_util/held_agents.rs:251` | `live_process_start` | stays: a test double, 71d |

The host's other uses of the crate are of the manager, `PtyHandle` and their values. They are 71b's.

## Boundaries

- New: `//packages/tddy-cli-sessions/api:api` and the library part `packages/tddy-cli-sessions/rules`. No external crate new to the workspace, no allowlist row added.
- Edges gained: `tddy-session-lifecycle` and `tddy-agent-launch` to both, `tddy-cli-sessions` to both, `tddy-daemon` to `tddy-cli-sessions` (a wiring node). None lost.
- `tddy-agent-launch` keeps P8 and goes on calling the tmux functions. Only the paths of what moves change there.
- `set_pty_spawner` is not touched: _Decisions_ 4.
- Not touched: the manager, `PtyHandle`, the detach watcher, the exit hook, `tmux/*.rs` beyond imports.

## Placement

**Streak:** `#flat-t4`, node 71, part c
**Unit:** standalone, one PR
**Base:** `master` (`fa0df7261`)
**Branch:** `feature/flat-t4/tmux-port`

## Dependencies

**It needs no open PR.** #1745 lists 71c as needing 71b. The code says otherwise:

- No signature here names the manager, `PtyHandle`, `AgentEnd`, `ReattachOutcome` or `ReattachSkip`, which is what 71b moves.
- The need is the other way. `attach_terminal_at_location` and `reattach_terminal_at_location`, which 71b puts behind a port, take a `SharedTmuxLocation`. That type goes to the interface here. So **71b is best built after this PR**.
- From #1745 (71) it needs only that an interface exists. Both PRs create `packages/tddy-cli-sessions/api`; whoever lands second adds its modules to the one that is there.

Open drafts that share files:

| PR | Overlap | Order |
|---|---|---|
| #1745 (71) | creates the same `api/` (`BUILD.bazel`, `lib.rs`, `mod.rs`); `tddy-cli-sessions/{BUILD.bazel, src/lib.rs}`, `tmux_exit_hook.rs`; agent launch's `cli_harness_tmux.rs`, `remote_agent_launch.rs`, `harness_launch.rs`, `BUILD.bazel`; `tddy-session-driver/src/session.rs`; `bazel/acceptance/agent-launch.txt` | any; 71 first is simpler, as it is smaller |
| #1738 (85b), and #1743 (85c) on it | `connection_service.rs`, `svc_host_builders.rs`, `tddy-session-lifecycle/{BUILD.bazel, Cargo.toml}`, `tests/agent_registry_support/mod.rs`, `tddy-agent-launch/BUILD.bazel`, `mount_host.rs`, `crates.json`, root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock` | **after #1738**: it is at the front of the queue |
| #1740 (75b) | agent launch's `opencode_cli_spawn/resume.rs`, `BUILD.bazel`; `bazel/acceptance/agent-launch.txt`, `crates.json`, the root files | any |
| #1742 (75c) | agent launch's `cli_harness_tmux.rs`, `svc_signal_delete_session.rs`, `opencode_cli_spawn.rs`, `resume.rs`, `session_record.rs`, `BUILD.bazel`; `svc_host_builders.rs` | any: import lines |
| #1744 (73) | `connection_service.rs`, `opencode_cli_spawn.rs`, manifests, `crates.json`, the root files | any |
| #1747 (85c1) | `crates.json`, the root files | any |
| #1739 (24e) | `Cargo.lock` | any |

#1746, #1748 and #1749 share nothing with it. `Cargo.lock` is regenerated with `//:crates_repin`.

## Draft PR contract

No row is cut, so there is no red guard. The contract is the baseline on `fa0df7261`:

- [x] Commit 1: this changeset.
- [x] `//tools/flat-dependencies:all`, run here with Bazel: 4 of 4 tests pass, with the allowlist as it is on `master`.
- [ ] The suites named under _Plan_ 6, the `host-tools` ones included, on `master`. They were **not** run here. `master`'s workflow `Bazel` runs them: it succeeded on `04133629f` (run 53316967719), and was still pending on
  `fa0df7261` (run 53320415109) when this was written. The builder reads that run before the first change.
- [ ] After the work: the same guard passes, and the allowlist is unchanged.
- [ ] After the work: the names of all tests of the crates touched are the same set, plus the new ones.
- [ ] After the work: in `tddy-session-lifecycle/src`, `git grep -nE 'tddy_cli_sessions::(tmux|tmux_location|process_start)'` finds `test_util/held_agents.rs` only, and one comment or none.

No stubs are pushed.

## Plan

### 1. The interface, `packages/tddy-cli-sessions/api`

`BUILD.bazel`: `tddy_rust_api(crate_name = "tddy_cli_sessions", proc_macro_crates = ["async-trait"], deps = [tddy-pty/contract, tddy-remote-shell/contract, tddy-rpc, tddy-terminal-rpc/api])`. `lib.rs` and `mod.rs`
in the usual shape. The crate gets `has_api = True` and `pub use tddy_cli_sessions_api::api;`. Callers that are deep modules write `tddy_cli_sessions_api::api::…`.

Moved by definition, unchanged:

| Item | From |
|---|---|
| `TmuxError` with `new`, `Display`, `Error` | `src/tmux.rs` |
| `ProcessStart` with `from_epoch_secs`, `epoch_secs` | `src/process_start.rs` |
| `TmuxUnreachable` with `new`, `terminal`, `Display`, `Error`; `TmuxClient`; `TmuxLocation`; `SharedTmuxLocation` | `src/tmux_location.rs` |

`TmuxClient::exit_code_in_output` names `tddy_pty_contract::ExitCodeInOutput`, the same type `tddy-pty/api` re-exports. `HostTmux`, `FakeTmuxLocation` and `WatchBackoff` stay in the crate, and so do `process_start`,
`live_process_start` and `group_has_live_member`.

New, `user_tmux.rs`:

```rust
/// An agent to run in a tmux session of its own.
pub struct AgentInTmux<'a> {
    pub os_user: &'a str,
    pub name: &'a str,
    pub worktree: &'a Path,
    /// Where the environment of its pane is handed over from.
    pub session_dir: &'a Path,
    pub argv: &'a [String],
}

/// The tmux of this host's OS users. Everything runs as the named user; nothing runs as the
/// daemon's own user instead.
#[async_trait]
pub trait UserTmux: Send + Sync {
    /// Whether this host can run tmux as `os_user`, decided before anything spawns.
    fn ensure_reachable(&self, os_user: &str) -> Result<(), Status>;

    /// The sessions on `os_user`'s tmux server: empty when no server runs.
    async fn list(&self, os_user: &str) -> Result<Vec<TmuxSession>, Status>;

    /// Whether session `name` lives. `Err` = could not tell, never read as gone here.
    async fn lives(&self, os_user: &str, name: &str) -> Result<bool, TmuxError>;

    /// Make session `name` in `worktree` when none lives; `true` when it was made.
    async fn ensure_session(&self, os_user: &str, name: &str, worktree: &Path) -> Result<bool, TmuxError>;

    /// Start `agent`, through `users_shell` when its user has one the host must go through, and
    /// answer the agent's pid.
    async fn start_agent(&self, agent: AgentInTmux<'_>, users_shell: Option<&dyn RemoteShell>) -> Result<u32, TmuxError>;

    /// The argv of a client attached to exactly `name`.
    fn attach_argv(&self, name: &str) -> Vec<String>;

    /// End session `name`. One that is already gone is `Ok`.
    async fn kill(&self, os_user: &str, name: &str) -> Result<(), TmuxError>;

    /// When the process `pid` of a recorded pane started; `None` when no process has that pid.
    fn pane_process_start(&self, pid: u32) -> Result<Option<ProcessStart>, TmuxError>;
}
```

### 2. The library part, `packages/tddy-cli-sessions/rules`

`tddy-cli-sessions-rules`, class `library`, one dependency, `tddy-rpc`. `src/session_names.rs` holds `agent_tmux_session_name`, `agent_tab_tmux_session_name` and `tmux_session_name`, with the private prefix and
`without_target_separators`, unchanged. Seven unit tests of `src/tmux.rs` move with them under the same names:

`a_tab_tmux_session_is_named_by_its_session_and_terminal_ids`, `a_tab_tmux_session_name_holds_no_tmux_target_separators`, `a_new_session_name_is_trimmed`, `an_empty_new_session_name_is_refused`,
`a_new_session_name_with_a_target_separator_is_refused`, `an_agent_tmux_session_is_named_after_the_full_session_id`, `an_agent_tmux_session_name_is_a_valid_new_session_name`.

Registered in `members` of the root `Cargo.toml`, both lists of the root `BUILD.bazel`, `crates.json` and `bazel/acceptance/agent-launch.txt`.

### 3. The implementation, `packages/tddy-cli-sessions/src/host_user_tmux.rs`

`pub struct HostUserTmux`, with `new(fs: Arc<dyn Fs>, runner: Arc<dyn UserProcesses>)`, implements `UserTmux` over the functions of `tmux.rs`, which keep their signatures:

- `list` passes its own `runner` to `list_tmux_sessions_with_runner`, as the host does today. Every other call goes through the process-wide runner, as today.
- The blocking calls (`list`, `lives`, `ensure_session`, `kill`) run on the blocking pool here, and no longer in the host.
- `start_agent` builds an `AgentTmuxStart` with its `fs`, `env: &[]` and `remain_on_exit: false`, the values of the one call in the host.
- `new` does not call `set_user_runner`. Whoever builds it installs the runner in plain sight, next to it.

Inside the crate `tmux.rs`, `tmux/{pane, pane_env, session, session_options}.rs`, `process_start.rs`, `tmux_location.rs` and its tests, and `cli_session_manager/{tmux_exit_hook, tmux_main, tmux_reattach, tmux_reattach/main_exit, tmux_terminal}.rs`
change imports where they name what moved. There is no re-export at an old path.

### 4. The host and the daemon

- `DaemonSessionHost` gains `user_tmux: Arc<dyn UserTmux>` and the builder `with_user_tmux(tmux)`, in a new file `svc_host_builders/svc_user_tmux_builder.rs`: `svc_host_builders.rs` has an oversized-file record.
- A host that was given none holds `NoUserTmux` (`svc_host_builders/stores.rs`, beside `NoWorkspaceSandboxProvisioner`). Every method that can refuse does, and names the builder. `attach_argv` cannot; it is only reached after
  `ensure_reachable`, which refuses.
- `local_tmux_survives`, `why_tmux_session_is_not_alive` and `CliManagerTerminalRoster` get the port from the host.
- `tmux_pane_root(fs, tmux, session_dir)` and `DaemonTerminalSessionStore::new(fs, manager, sandboxes, tmux)` take it as well. A start that cannot be read is `PaneRootRefusal::Unreadable`, never `Gone`.
  Callers: `svc_terminal_ports.rs:57`; `tests/session_process_roots.rs` (6 calls); `whole/terminal-tests/tests/{sandbox_terminal_parity_acceptance.rs:208, deleted_jail_recording.rs:60}`.
- `tddy-daemon/src/runtime/mount_host.rs`, `build_connection_impl`: one `BackendUserRunner`, given to `tddy_cli_sessions::tmux::set_user_runner` beside `set_user_terminals`, and to `HostUserTmux` in `.with_user_tmux(…)`.
  The `BackendUserRunner` built for `with_github_cli` there can be the same one.

### 5. Agent launch and the driver: paths only

- Names, from the library: `claude_cli_tmux.rs`, `cli_harness_tmux.rs`, `remote_agent_launch.rs`, `svc_signal_delete_session.rs`.
- `ProcessStart`, `TmuxError`: `supervised_signal.rs`, `stop_target.rs`, `tmux_agent_end.rs`, `tmux_main_roster.rs`, `tests/supervised_signals.rs`.
- The `TmuxLocation` family: `opencode_cli_spawn.rs`, `opencode_cli_spawn/{harness_launch, resume, resume/session_record, restore_tabs/roster/wrapped_tabs}.rs`, `remote_agent_launch.rs`,
  `remote_agent_launch/{target_agent_tab, target_tmux_location, target_tmux_location/tests}.rs`; `tddy-session-driver/src/session.rs:19`.

### 6. Tests

**Ten places build a host whose suite runs tmux**, and get it from one helper, `tddy-session-lifecycle/tests/host_tmux_support/mod.rs`: `with_this_hosts_tmux(host)` installs the runner and the real `HostUserTmux`.

- Shared modules: `tests/support/mod.rs`, `tests/support/tab_daemon.rs`, `tests/{tmux_agent_support, resume_roster_support, agent_registry_support, cursor_cli_support, remote_target_tmux_reconnect}/mod.rs`.
- Suites with a host of their own: `whole/cli-agent-tests/tests/{claude_cli_tmux_reattach_acceptance, cli_harness_tmux_acceptance}.rs`, `whole/wiring-tests/tests/refused_delete_keeps_the_session_acceptance.rs`.

All of them are compiled by `whole/` parts, which may name the implementation. `whole/wiring-tests` gains `tddy-cli-sessions`; the other four parts have it. The suites of `tests/` start no tmux.

**A missed place may not fail.** With no runner a probe of agent launch logs and answers "not alive". So after the change the builder searches the output of every session-host suite for
`no runner for user processes was installed`, and explains each hit or injects tmux there.

Imports only: `tests/tmux_agent_support/{mod, close_session}.rs`, `whole/worktree-tests/tests/{delete_session, claude_cli_tmux_session_acceptance}.rs`, `whole/terminal-tests/tests/tmux_wrapped_tab_acceptance.rs`,
`tddy-cli-sessions/tests/tmux_reattach.rs`.

New, in `tddy-cli-sessions/tests/user_tmux_port.rs`, on a private tmux server with the tag `host-tools`, through `Arc<dyn UserTmux>`:

- `a_session_made_through_the_port_lives_until_it_is_killed`
- `a_session_that_lives_is_not_made_again`
- `an_agent_started_through_the_port_runs_its_argv_in_its_worktree`
- `a_listing_through_the_port_names_the_users_sessions`

New, in `tddy-session-lifecycle/tests/host_given_no_tmux.rs`, with no tmux on the host:

- `a_tmux_tab_on_a_host_given_no_tmux_is_refused_naming_the_builder`
- `a_pane_root_on_a_host_given_no_tmux_is_unreadable_and_not_gone`

Run by the builder: `:all` of `tddy-cli-sessions`, its `rules` and its wiring part, `tddy-agent-launch`, `tddy-session-driver`, `tddy-session-lifecycle` and its `cli-agent-tests`, `terminal-tests`, `tools-cli-tests`,
`wiring-tests` and `worktree-tests`; the tmux suites with `--config=host-tools`; `//tools/flat-dependencies:all`; `scripts/run-ci-script-checks.sh`. CI runs the daemon's.

## What is left of P282

| Node | Changed by this plan |
|---|---|
| 71b | needs 71 and, for `SharedTmuxLocation`, 71c |
| 71d | also takes `set_pty_spawner` out of the host, and `live_process_start` out of `test_util/held_agents.rs` |

P308 (`tddy-session-lifecycle` → `tddy-spawn`) loses two of its uses here: both `BackendUserRunner`s of the host. P8 (node 77) can use `UserTmux` for agent launch, and then the process-wide runner can go.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **Standalone, and before 71b.** #1745 proposed 71b first. Nothing here needs it, and 71b needs a type from here.
2. **The names are a library, the process start is not.** #1745 proposed a library part for both. Reading when a process started asks the operating system, and a library does no I/O
   ([guide](../guides/flat-dependencies.md), § The classes). So its value goes to the interface and the reading behind the port. Alternative for the names: functions in the interface, which saves a package; the guide keeps rules out of it.
3. **The read of a pane's start is a method of `UserTmux`, not a port of its own.** The host reads a start only to check a recorded tmux pane. A second port would be a second injection with one caller.
4. **`set_pty_spawner` stays in `DaemonSessionHost::new`.** #1745 gave it to 71c. More than 120 test files build a manager with no spawner and rely on the host to set it. 71d touches those files anyway, when they stop building a real manager.
5. **A builder, not a field of `HostAssembly`.** `tddy-session-lifecycle-contract` is a contract and may not name an interface. A builder also leaves the hosts of other packages alone: no suite of `tddy-daemon-rpc`, `tddy-daemon`,
   `tddy-session-files` or `tddy-telegram-control` records a tmux session. The cost is that a program can forget it, and then each tmux call is refused by name.
6. **One text changes.** When the blocking pool loses a task, which takes a panic, the host says today that the probe, the kill or the start "did not finish". The adapter now reports that as a `TmuxError`, so the sentence around it is the one of an
   ordinary failure, and a lost start is `FAILED_PRECONDITION` and not `INTERNAL`. A lost re-attach probe is logged and reads as gone.
7. **`AgentInTmux` and not `AgentTmuxStart` in the port.** The second carries a filesystem and two options the host never sets, and its `start` method would have to become a function for all its callers in agent launch.
8. **The process-wide runner stays**, because agent launch calls the functions directly until P8 is cut.
9. **Moves are by hand** (operator, 2027-01-02): item bodies into `api/` and `rules/`, no whole file.
10. **Self-review of the contract against this changeset:** no row is deleted, and none is claimed. Every use of `tmux`, `tmux_location` and `process_start` in the host's `src/` is in the table above.

## Green wave

After #1738, because of the shared host and daemon files. Nothing else holds it. About 55 files, most of them import lines.
