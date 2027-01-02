# flat-t4 n71b: a daemon's CLI sessions are reached through a port (#flat-t4 71b)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-cli-sessions/api` gets the ports for the rest of the session manager. `CliSessionManager` implements them; nothing in what it does changes.
- `tddy-agent-launch` and `tddy-session-lifecycle` hold the manager as `Arc<dyn CliSessions>`, and a running terminal as `Arc<dyn SessionTerminal>`.
- Who builds the manager keeps the concrete type: `tddy-daemon`, `tddy-session-driver`, `DaemonSessionHost::new` and the tests.
- The values both sides name go to the interface.
- The wired daemon behaves as before: the same argv, environments, tmux runs, refusals, messages, announcements and logs.

## Rows cut

None. **P282** (`tddy-session-lifecycle` → `tddy-cli-sessions`) is cut by 71d, and **P8** (`tddy-agent-launch` → `tddy-cli-sessions`) by node 77. _What is left_ says what each still has to do.

## Boundaries

- No new package, part or target, no `crates.json` row, no external crate new to the workspace, no allowlist row added, no stub, no re-export at an old path.
- Edges gained: `tddy-session-lifecycle/whole/cli-agent-tests` and `tddy-daemon-rpc` to the interface. `tddy-session-split`'s tests to `tddy-terminal-rpc/api`. Agent launch has the interface from 71, the host from 71c. Edges lost: none.
- Not touched: the detach watcher, the exit hook, the recorder, the PTY spawn, the tmux functions, `set_pty_spawner`, `set_user_terminals`, `tasks()`.
- `tddy-daemon/src` needs no change: it subscribes, installs and kills on the concrete manager.

## Placement

**Streak:** `#flat-t4`, node 71, part b
**Unit:** standalone, one PR
**Base:** `master` (`808923fed`)
**Branch:** `feature/flat-t4/manager-port`

## Dependencies

**It needs two open PRs by contract.** #1745 listed #1732, #1739 and #1740 too; #1732 has landed, and the other two are not needed.

| PR | Needed? | Why |
|---|---|---|
| **#1745** (71) | **yes** | `tddy-cli-sessions/api` with `MainTerminals`, `RenderedMain`, `SessionTerminal` and `ExitHook`. This PR extends `SessionTerminal`, and spawns agent launch's mains through `spawn_main` |
| **#1751** (71c) | **yes** | `SharedTmuxLocation` in the interface: `TmuxRun`, `ClientTab`, `ClientMain` and `reattach_terminal_at_location` carry one. It also edits most of the same host and agent-launch files |
| #1740 (75b) | no | Shares `launch_ports.rs`, `opencode_cli_spawn/resume.rs` and agent launch's `BUILD.bazel`. Its types are not named here. Any order |
| #1739 (24e) | no | No source file in common. At most `Cargo.lock` |

Overlap with the other open drafts, none of it a contract:

| PR | Shared files | Order |
|---|---|---|
| #1753 | `tddy-session-lifecycle/whole/cli-agent-tests/BUILD.bazel`, `Cargo.lock` | it lands first: it repairs `master` |
| #1738 (85b) | the host's `BUILD.bazel` and `Cargo.toml`, `Cargo.lock`, and only if this PR has to edit them | #1751 is built after #1738, so it has landed by then |
| #1743 (85c) | `tddy-daemon-rpc/{BUILD.bazel, Cargo.toml}`, the host's manifests, `Cargo.lock`. Not `home_terminal_leases.rs`, not `session.rs` of the driver | any |
| #1742 (75c) | `launch_ports.rs`, `conversation_spawn.rs`, `session_list_feed_ports.rs`, `cli_harness_tmux.rs`, `opencode_cli_spawn.rs`, `opencode_cli_spawn/{resume, session_start}.rs`, `cli_branch_starts.rs`, `svc_host_builders.rs` | any; the second one rebases line by line |
| #1744 (73) | `launch_ports.rs`, `session_list_feed_ports.rs`, `svc_signal_delete_session.rs`, `opencode_cli_spawn.rs`, `opencode_cli_spawn/session_start.rs`, `cli_branch_starts.rs`, `connection_service.rs` | any |
| #1752 (74) | `split_agent_pty_tests.rs`: both edit #1745's double. `launch_ports.rs`, `opencode_cli_spawn.rs`, `opencode_cli_spawn/session_start.rs`, `cli_branch_starts.rs` | any; whoever is second keeps the four methods of § 1 on the double |

#1742, #1744 and #1752 hold a plan only, so their files are read from their changesets.

## Draft PR contract

No row is cut, so there is no red guard.

- [x] Commit 1: this changeset.
- [x] `//tools/flat-dependencies:all` on `808923fed`, with Bazel: 4 of 4 tests pass.
- [ ] After the work: the same guard passes and the allowlist is unchanged.
- [ ] After the work: no test name is lost in a crate this PR touches.
- [ ] After the work, `git grep -n 'CliSessionManager\|PtyHandle' -- packages/tddy-agent-launch/src` finds test code and comments only.
- [ ] After the work, the same in `packages/tddy-session-lifecycle/src` finds `DaemonSessionHost::new`, the re-export in `lib.rs`, `test_util`, unit tests and comments.

No stubs are pushed.

## Plan

### 1. The interface, `packages/tddy-cli-sessions/api`

**A terminal.** #1745's `SessionTerminal` grows by four methods. `TerminalDescriptor` and `TerminalSession` are the values and port of `tddy-terminal-rpc/api`, which exist.

```rust
pub trait SessionTerminal: Send + Sync {
    // pid, ended, task_status, capture: as in 71
    /// Its id, kind, pid and, for a tmux client, the session it is attached to.
    fn descriptor(&self) -> TerminalDescriptor;
    /// The directory it was started in.
    fn worktree_path(&self) -> &Path;
    /// The supervisor a signal to it goes through, when the supervisor spawned it.
    fn supervisor_socket(&self) -> Option<&Path>;
    /// The same terminal, as a client streams, resizes and writes to it.
    fn stream(self: Arc<Self>) -> Arc<dyn TerminalSession>;
}
```

**The manager**, one trait for each topic, beside 71's `MainTerminals`. Names and parameters are the manager's own, so most call sites do not change. Each `Arc<PtyHandle>` becomes `Arc<dyn SessionTerminal>`.

```rust
/// Which terminals run, and which sessions hold a live agent.
#[async_trait]
pub trait HeldTerminals: Send + Sync {
    /// The session's main terminal.
    async fn get(&self, session_id: &str) -> Option<Arc<dyn SessionTerminal>>;
    async fn get_terminal(&self, session_id: &str, terminal_id: &str) -> Option<Arc<dyn SessionTerminal>>;
    async fn list_terminals(&self, session_id: &str) -> Vec<Arc<dyn SessionTerminal>>;
    async fn live_agent_sessions(&self) -> LiveSessions;
    async fn unreachable_agent_sessions(&self) -> Vec<String>;
}

/// Stopping what runs.
#[async_trait]
pub trait TerminalStops: Send + Sync {
    async fn mark_main_stopping(&self, session_id: &str);
    async fn stop_terminal(&self, session_id: &str, terminal_id: &str) -> bool;
    async fn stop_session(&self, session_id: &str);
    async fn stop_session_unheld(&self, session_id: &str);
    async fn stop_session_for_delete(&self, session_id: &str);
    async fn kill_all(&self);
}

/// Starting and re-attaching the tabs of a session, and the roster they are recorded in.
#[async_trait]
pub trait SessionTabs: Send + Sync {
    async fn start_terminal(&self, session_id: &str, worktree_path: PathBuf, shell_path: &str, os_user: Option<&str>) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    async fn start_agent_terminal(&self, session_id: &str, worktree_path: PathBuf, kind: &str, argv: Vec<String>, os_user: Option<&str>) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    async fn start_tmux_terminal(&self, session_id: &str, worktree_path: PathBuf, os_user: &str, argv: Vec<String>, tmux_session: &str) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    async fn start_terminal_under_id(&self, session_id: &str, terminal_id: &str, worktree: PathBuf, terminal: RecordedTerminal, os_user: Option<&str>) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    async fn spawn_rendered_client_tab(&self, session_id: &str, terminal_id: &str, worktree_path: PathBuf, client: ClientTab) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    async fn attach_terminal_to_tmux(&self, session_id: &str, terminal_id: &str, kind: &str, worktree: PathBuf, os_user: &str, tmux_session: &str) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    async fn reattach_terminal(&self, session_id: &str, terminal_id: &str, kind: &str, worktree: PathBuf, os_user: &str, tmux_session: &str) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    async fn reattach_terminal_at_location(&self, session_id: &str, terminal_id: &str, kind: &str, worktree: PathBuf, location: SharedTmuxLocation, tmux_session: &str) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    /// The one writer of every session's tab roster.
    fn tab_rosters(&self) -> &dyn TabRosters;
}

#[async_trait]
pub trait TabRosters: Send + Sync {
    async fn record(&self, session_dir: &Path, entry: TabEntry) -> anyhow::Result<()>;
    async fn forget(&self, session_dir: &Path, terminal_id: &str) -> anyhow::Result<()>;
}

/// What surrounds the launch of a session's main agent.
#[async_trait]
pub trait MainLaunches: Send + Sync {
    /// Held until the returned claim is dropped. Taken before the first await.
    async fn claim_main_launch(&self, session_id: &str) -> Result<Box<dyn MainLaunchClaim>, MainLaunchRefusal>;
    /// A main whose process is a transport's client.
    async fn spawn_rendered_client_main(&self, session_id: &str, main: ClientMain) -> anyhow::Result<Arc<dyn SessionTerminal>>;
    fn run_exit_hook_on_agent_exit(&self, session_id: &str, os_user: &str, name: &str, on_exit: ExitHook);
    async fn exit_hook_settled(&self, session_id: &str);
    /// Keep `workflow` until the session's agent ends.
    async fn attach_managed_workflow(&self, session_id: &str, workflow: Box<dyn SessionScopedResource>);
    async fn expose_terminal_to_livekit(&self, session_id: &str, metadata: SessionParticipantMetadata);
    async fn ensure_exposed_terminal(&self, session_id: &str, at: &TerminalAddress, exposure: &dyn TerminalExposure) -> Result<bool, Status>;
}

/// Released when dropped.
#[must_use = "the claim is released as soon as it is dropped"]
pub trait MainLaunchClaim: Send {}

/// The tab of a tool session: a process with no terminal.
#[async_trait]
pub trait ProcessTabs: Send + Sync {
    async fn register_process_tab(&self, session_id: &str, kind: &str, pid: u32, exit: ExitReceiver, holder: Arc<dyn ProcessTabHolder>) -> anyhow::Result<()>;
    async fn process_tab(&self, session_id: &str) -> Option<ProcessTab>;
    async fn signal_process_tab(&self, session_id: &str, signal: i32) -> Result<(), SignalRefused>;
}

/// What is announced about agents.
pub trait AgentAnnouncements: Send + Sync {
    fn agent_ends(&self) -> broadcast::Receiver<AgentEnd>;
    fn announce_reattach(&self, session_id: &str, outcome: ReattachOutcome);
}

/// The CLI sessions of a daemon: every topic above, over one set of terminals.
pub trait CliSessions:
    MainTerminals + HeldTerminals + TerminalStops + SessionTabs + MainLaunches + ProcessTabs + AgentAnnouncements + TerminalControl
{
}

impl<T> CliSessions for T where
    T: MainTerminals + HeldTerminals + TerminalStops + SessionTabs + MainLaunches + ProcessTabs + AgentAnnouncements + TerminalControl
{
}
```

`TerminalControl` is the control-lease port of `tddy-terminal-rpc/api`, which exists. No two of these traits share a method name.

**Values**, moved by definition and unchanged unless it says so:

| Item | From `src/cli_session_manager/` | Note |
|---|---|---|
| `AgentEnd`, `AgentEndCause`, `AgentStart` | `agent_end.rs` | `AgentEnd::for_ended_main` reads the crate's own types, so it stays, as the function `end_of_main` |
| `ReattachOutcome`, `ReattachSkip` with its `Display`, `ReattachFinished` | `reattach_outcome.rs` | |
| `ProcessTab`, `ProcessTabHolder`, `SignalRefused`, `TDDY_CODER_KIND` | `process_tab.rs` | |
| `MainLaunchRefusal` | `main_launch_claim.rs` | the struct `MainLaunchClaim` stays, implements the trait of that name, and is no longer exported |
| `RecordedTerminal` | `recorded_terminals.rs` | |
| `ClientTab`, `ClientMain` | `launch.rs` | `ExitCodeInOutput` is named from `tddy-pty/contract` |
| `TmuxRun` | `tmux_reattach.rs`, `tmux_reattach/main_exit.rs` | see § 2 |

`MAIN_TERMINAL_ID` does not move: `tddy-terminal-rpc/api` already has it, with the same value. The crate's copy goes, and its users name that one.

Dependencies the interface gains: `tddy-changeset/format` (`TabEntry`, `SessionParticipantMetadata`), `tddy-daemon-extensions`, `tddy-daemon-kernel/api` (`LiveSessions`), `tddy-daemon-sandbox/api` (`SessionScopedResource`). A library, a contract and two interfaces; none of them
leads back. It cannot name `tddy-core`, which re-exports the first.

### 2. The implementation, `packages/tddy-cli-sessions/src`

- A new directory `cli_session_manager/ports/`, one file for each topic. Every method calls the manager's own method of that name, which keeps its signature: about 60 suites and the two programs call those.
- `impl SessionTerminal for PtyHandle` gains the four methods, and `PtyHandle` implements `TerminalSession`, with the bodies of the host's `DaemonTerminalSession`.
- `TabRosterStore` implements `TabRosters`. `impl TerminalControl for CliSessionManager` has the bodies of the host's `CliManagerTerminalControl`.
- `ManagedWorkflowRegistry` holds `Box<dyn SessionScopedResource>`, and the manager's own `attach_managed_workflow` takes one. `ManagedWorkflow` implements that trait already, and the manager only keeps and drops it.
- **`TmuxRun::with_location` fills a missing location with this host's tmux (`HostTmux`).** The interface may not do that, so there it only keeps what it is given, with read accessors. A function in the crate, `on_this_host_unless_located(run)`, fills it in under the same condition: a tmux
  session and an OS user are named, and no location is. It is applied in `pty_spawn.rs:143` and at the top of `spawn_rendered_client_main` and `spawn_rendered_client_tab`. Without it a client main in tmux that names no location would read as "agent ended" when only its client did.

### 3. Agent launch, `packages/tddy-agent-launch/src`

**Fields** that become `Arc<dyn CliSessions>`: `LaunchSessions.cli_manager` (`launch_ports.rs:146`), `GrillMeConversationSpawnHandler.cli_manager` (`conversation_spawn.rs:82`), `TerminateAgent.cli` (`terminate_task.rs:190`), the lister in `session_list_feed_ports.rs:46`.

**Borrows** `&'a Arc<CliSessionManager>` that become `&'a dyn CliSessions`: `HostPtySession.manager` (`spec_launch.rs:310`), `opencode_cli_spawn/session_start.rs:27`, `opencode_cli_spawn/harness_launch/tmux_pane.rs:6`, `:36`, `harness_launch.rs:314`, `opencode_cli_spawn/resume.rs:318`, `RosterRestore.cli_manager`
(`restore_tabs/roster.rs:47`). `RosterRestore.roster_store` becomes `&'a dyn TabRosters`.

**Parameters** `&CliSessionManager`. A function that uses one topic takes that topic:

| Takes | Functions |
|---|---|
| `&dyn MainTerminals` | `claude_cli_spawn.rs:8` |
| `&dyn MainLaunches` | `resume_guard.rs:17`, `cli_resume_token.rs:109` |
| `&dyn SessionTabs` | `tmux_main_roster.rs:25`, `target_tab.rs:61`, `:97`, `target_tmux_tab.rs:258`, `target_agent_tab.rs:63` |
| `&dyn CliSessions` | `claude_cli_tmux.rs:60`, `:91`, `:179`, `cli_harness_tmux.rs:59`, `:121`, `:181`, `:241`, `:305`, `:374`, `svc_resume_claude_cli_session.rs:14`, `stop_target.rs:60`, `:115`, `svc_signal_session.rs:10`, `:29`, `:64` |

The builder narrows a row of the last line where the body allows it, and widens one of the others where it does not.

**Handles**: `claude_cli_tmux.rs:20`, `cli_harness_tmux.rs:124`, `spec_launch.rs:413`, `:425`, `remote_agent_launch.rs:267`, `:630`, `target_tab.rs`, `target_tmux_tab.rs:263`, `target_agent_tab.rs:69`, and `remote_agent_launch/startup.rs` (four functions, `&dyn SessionTerminal`). `handle.pty_done` becomes
`handle.ended()`, `.capture` `.capture()`, `.pid` `.pid()`.

**Calls that change**, beyond types:

- `spec_launch.rs:434` `spawn_rendered_main` becomes 71's `spawn_main`, with `prompt: None` and no `flags`, for which the argv is passed on as it is.
- `claude_cli_spawn.rs:12-16` becomes `record_main(session_id, tddy_data_dir)`, which names the same path.
- `cli_harness_tmux.rs:133` `attach_main_to_tmux` and `:265` `reattach_main` become `attach_terminal_to_tmux` and `reattach_terminal` with `MAIN_TERMINAL_ID`: that is all the first two do. Mind the order of the arguments.
- `opencode_cli_spawn.rs:496` and `resume.rs:595` box the workflow.
- `svc_start_claude_cli_session.rs:15`, `tool_process_tab.rs:18` and `target_tmux_location.rs:12`: paths.

**Two traps of a `dyn` field.** `&self.cli_manager` no longer coerces to the manager: with an `Arc<dyn …>` it is written `&*self.cli_manager` (`cli_branch_starts.rs:232`, `:356`, `cli_agent_steps/resumed_wiring.rs:92`, `svc_signal_delete_session.rs:179`, `svc_signal_session.rs:170`, `resume.rs`,
`session_list_feed_ports.rs`). And `Arc::clone(&concrete)` does not turn into an `Arc<dyn …>`, where `concrete.clone()` does; this only concerns who still holds the concrete manager.

### 4. The session host, `packages/tddy-session-lifecycle/src`

- `connection_service.rs:87`: the field `cli_manager` becomes `Arc<dyn CliSessions>`. `DaemonSessionHost::new` still takes the concrete manager, calls `set_pty_spawner` and `tasks()` on it, and then stores it. So `handler_state.rs` does not change, and neither do about 90 suites.
- `terminal_session_adapter.rs`: `DaemonTerminalSession` goes, since `stream()` is that adapter; nothing outside the file names it. The store holds the port, and its `new` takes it: an `Arc` of the real manager coerces there.
- `svc_terminal_ports.rs`: `CliManagerTerminalControl` goes. `terminal_control()` answers `self.cli_manager.clone()`, the same lease. The roster, the re-attach and `terminal_manager()` name the port, and `agent_ends()` the interface's `AgentEnd`.
- `StartedTab.handle` (`recorded_tabs.rs:34`), `session_tabs.rs:56-62`, `session_process_roots.rs:122-140`, `svc_freeze_watchdog.rs:220`: through the methods of the handle. `TerminalRoster::list` is `descriptor()`.
- `&*`: `svc_terminal_ports.rs:284`, `terminal_session_adapter.rs:266`, `svc_shutdown_terminations.rs:156`, and the tab launches of `target_tabs.rs:43`, `target_agent_tabs.rs:46`, `target_tmux_tabs.rs:132`.
- Paths only: `session_notifications.rs`, `agent_run_records.rs`, `svc_reattach_live_tmux_tabs.rs`, `svc_reattach_live_tmux_tabs/target_chains.rs`, `close_tabs.rs:342`.
- `test_util/held_agents.rs:47` and `signal_session_unit_tests.rs:141` start a main with `start_with_options` on the host's field. They use `spawn_main`. **It clears the environment, where the other inherits it**: `held_agents` runs `touch` and `sleep` by name, so it hands over `PATH`. The unit test
  runs `/bin/sleep`.

### 5. The others

- `tddy-daemon-rpc/src/exec_tool/home_terminal_leases.rs:18`: `AgentEnd` from the interface. `BUILD.bazel` gains it, and `Cargo.toml` gains `tddy-cli-sessions` with the usual comment, as the interface has no Cargo package. That changes `Cargo.lock`, by `//:crates_repin`.
- `tddy-session-driver/src/session.rs`: it keeps the concrete manager, and holds its terminal as `Arc<dyn SessionTerminal>`, because `launch_host_pty` and `launch_on_target` answer one. `resize` and `send_input` go through `stream()`, and the first is awaited.
- `tddy-session-split/src/svc_spawn_split_agent/split_agent_pty_tests.rs`: #1745's `AnUnwatchedTerminal` gains the four methods, which fail the test like its others. Its `BUILD.bazel` gains `tddy-terminal-rpc/api` as a dev-dependency, for the types they name.

### 6. Tests

No file moves, and no test is renamed or lost.

- Agent launch: ten suites under `tests/` and five unit-test modules build a real manager and go on doing so, under P8. They pass `&*manager` where they had `&manager` on an `Arc`, and read the handle through its methods (`remote_agent_launch_acceptance.rs:844`, `:912`, `target_shell_tab_acceptance.rs:119`, `:243`,
  `target_agent_tab_acceptance.rs:474`, `project_home_launch_tests.rs:140`).
- The host: paths of moved values in `tests/agent_run_record_acceptance.rs` and `whole/cli-agent-tests/tests/claude_cli_tmux_reattach_acceptance.rs`. The suites that call `start_with_options` do it on a manager they hold themselves, so they do not change.
- `tddy-cli-sessions`: paths in `tests/{tmux_agent_end, tmux_reattach}.rs`, `whole/wiring-tests/tests/agent_end.rs` and the unit tests of the moved values.

New, in `tddy-cli-sessions/whole/wiring-tests/tests/cli_sessions_port.rs`, on the real pump and through `Arc<dyn CliSessions>`:

- `a_tab_started_through_the_port_is_listed_with_its_id_kind_and_pid`
- `a_terminal_reached_through_the_port_echoes_the_input_it_is_sent`
- `a_second_launch_claim_is_refused_until_the_first_is_dropped`
- `a_lease_claimed_through_the_port_is_gone_when_its_session_is_deleted`
- `a_managed_workflow_is_dropped_when_its_sessions_agent_ends`

New, in `tddy-cli-sessions/tests/tmux_reattach.rs` (tag `host-tools`), for the trap of § 2:

- `a_client_main_that_names_no_location_is_watched_in_this_hosts_tmux`

Run by the builder: `:all` of `tddy-cli-sessions` and its wiring part, `tddy-agent-launch` and its wiring part, `tddy-session-driver`, `tddy-session-split`, `tddy-session-lifecycle` and its `cli-agent-tests`, the unit tests of `tddy-daemon-rpc`; the tmux suites with `--config=host-tools`;
`//tools/flat-dependencies:all`; `scripts/run-ci-script-checks.sh`. CI runs the other parts and the daemon's.

### 7. Order of the commits

Each one compiles.

1. The values, `TmuxRun` and `MAIN_TERMINAL_ID`, with every importer.
2. The traits and the manager's implementation, with the new suite.
3. Agent launch and the driver.
4. The host.

If the PR grows too large to review, commit 4 is where it is cut; it then needs `&*` and `.clone()` at the host's calls into agent launch in commit 3, and becomes the first part of 71d.

## What is left

**P282, for 71d:**

- `DaemonSessionHost::new` takes `Arc<dyn CliSessions>`; `set_pty_spawner` goes to whoever builds the manager, and the task registry is handed in beside it.
- The re-exports `lib.rs:41`, `:98` and `session_dir_recorded_history.rs:14` go, and importers in `tddy-daemon-rpc`, `tddy-daemon` and the suites name the owner.
- `main_capture_recording_path` and `MAIN_CAPTURE_RECORDING` go to `tddy-cli-sessions/rules`, which 71c makes. The path is built with `unified_session_dir_path`, which is in the library `tddy-changeset/format`.
- `test_util` and the unit tests that build a real manager get a double or move. So do the suites of `tests/`.

**P8, for node 77:** the tmux functions, `HostTmux`, `process_start`, `exit_hook_capture`, the set-up of a managed workflow (`session_toolcall`), the recording path of a jailed main, and agent launch's own tests.

## Decisions

Taken by the planning agent, 2027-01-02.

1. **It needs #1745 and #1751, and neither #1739 nor #1740.** The last two were named for the files they shared with agent launch. #1739 no longer shares any, and #1740 shares three, by single lines.
2. **One trait for each topic, and one that joins them.** A function says what it uses, and a double implements one topic. Alternative: one trait of some forty methods, which every double would have to fill. `CliSessions` is there because the host and `LaunchSessions` hold one manager, and because two
   handles to one set of terminals could be wired apart.
3. **The handle stays one trait, and its streaming side is a second, existing one.** `SessionTerminal` could extend `TerminalSession`, but both have a `capture`, and a call would be ambiguous. `stream()` also replaces the host's adapter.
4. **The lease is `TerminalControl`.** The port exists, and the host's adapter did nothing but rename. The manager's lease methods stay, for its tests.
5. **The host's field changes here and not in 71d.** Otherwise nine methods of the ports and the whole lease would have no caller in this PR, and every call from the host into agent launch would be edited twice. The constructor waits, because changing it touches about 90 suites that 71d edits anyway.
6. **The manager's own methods keep their signatures.** The suites and programs that build a manager call them on the concrete type and do not change.
7. **`agent_starts`, `reattach_finished` and `start_with_options` are not in the port.** Only the daemon's wiring and tests call them.
8. **No default in `TmuxRun`.** Naming this host's tmux for a run without a location is a rule of the module, so it stays in it. One test pins it.
9. **Hand moves** (operator, 2027-01-02): item bodies into `api/`, and the two host adapters' bodies into the crate. No whole file moves.
10. **4/5, and about 100 files.** Some 55 of them change paths, types or a `&*` and nothing else. What takes care is § 2's location and § 4's cleared environment.
11. **Self-review of the contract against this changeset:** no row is deleted and none is claimed. Every method of the ports has a production caller in §§ 3 to 5, found by searching agent launch, the host, the driver, the daemon and the RPC crate for each public method of the manager.

## Green wave

After #1745 and #1751, which is itself built after #1738.
