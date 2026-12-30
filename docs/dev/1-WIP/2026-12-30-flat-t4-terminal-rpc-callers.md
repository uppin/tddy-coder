# flat-t4 n45: terminal-rpc callers on its api (#flat-t4 45)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-terminal-rpc/api` gains the ports its callers use: a live terminal, the store that finds one, the control
  lease, and the login shell of an OS user. It also gains the reserved id `main`.
- `tddy-daemon-rpc` and `tddy-agent-launch` name only that api.
- `tddy-daemon` installs the login-shell lookup on the session host.
- No behaviour changes in the daemon or the coder.

## Rows cut

| Row | From | To |
|---|---|---|
| P33 | `tddy-agent-launch` | `tddy-terminal-rpc` |
| P150 | `tddy-daemon-rpc` | `tddy-terminal-rpc` |

**Left out: P312** (`tddy-session-lifecycle`), for a follow-up node **n45b**. See `## Decisions`. P82
(`tddy-coder`) belongs to n54.

## Boundaries

- New edges: `tddy-agent-launch`, `tddy-daemon-rpc` -> `tddy-terminal-rpc/api`. `tddy-daemon` (wiring) already
  depends on the implementation. The api gains the proc macro `async-trait`, which the crate already uses. No
  external crate is new.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; `terminal_session.proto` and its generated code; the
  bridge, the nine handlers and the relay, except for import paths.
- Not moved, because no caller of a cut row names them: `TmuxHost`, `TmuxListing`, `TerminalRoster`, `TerminalLaunch`,
  `TerminalKind`, `TerminalDescriptor`, `MainReattach`, `RecordedTerminalHistory`, `TerminalSessionPorts`. They are
  n45b's.
- Size (`lines.py`, production / tests): `tddy-agent-launch` 36,040 / 20,992, `tddy-daemon-rpc` 25,654 / 42,920,
  `tddy-session-lifecycle` 19,876 / 45,236, `tddy-daemon` 6,875 / 17,947, `tddy-terminal-rpc` 2,377 / 3,191, its api
  79 / 0. The first four are over the limit and get path changes and a few lines each. About 60 lines move from
  `tddy-terminal-rpc` to its api. Treatment: none.

## Placement

**Streak:** `#flat-t4`, node 45
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/terminal-rpc-callers`
**Why standalone:** the node map gives it no needs.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1615 (n40, ready) | `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, `tddy-daemon/src/runtime/mount.rs` (the same builder chain), `exec_tool.rs`, `project_home/daemon_home.rs`, `BUILD.bazel` of `tddy-agent-launch` and `tddy-daemon-rpc` |
| #1617 (n49, draft; planned edits) | `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, the same two `BUILD.bazel` |
| #1620 (n52, draft; planned edits) | `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount.rs`, `exec_tool.rs`, `project_home/daemon_home.rs`, the same two `BUILD.bazel` |
| #1618 (n55, draft; planned edits) | `handler_state.rs` |

All are neighbouring lines (one more field, one more builder call), not the same change.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P33.json` and `P150.json`, so `guard_test` fails on exactly those two edges
until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1. Best after #1615, which is ready and edits the same builder chain.
**Greenable independently:** yes.
**Blocks:** n45b.

## Plan

### 1. `tddy-terminal-rpc/api`

`BUILD.bazel` gains `proc_macro_crates = ["async-trait"]`. `mod.rs` declares and exports the new modules.

`api/session.rs`, moved from `src/session.rs` with its docs:

```rust
#[async_trait]
pub trait TerminalSession: Send + Sync {
    fn capture(&self) -> Arc<Mutex<TerminalCapture>>;
    fn subscribe_stdout(&self) -> broadcast::Receiver<Bytes>;
    fn snapshot_and_subscribe(
        &self,
    ) -> Result<(ScreenSnapshot, broadcast::Receiver<Bytes>), tddy_rpc::Status> {
        snapshot_and_subscribe(&self.capture(), || self.subscribe_stdout())
    }
    fn subscribe_pty_done(&self) -> watch::Receiver<bool>;
    fn subscribe_acked_offset(&self) -> watch::Receiver<u64>;
    fn resizable(&self) -> bool { true }
    fn requires_control(&self) -> bool { true }
    async fn resize(&self, rows: u16, cols: u16);
    fn send_input(&self, data: Bytes, input_offset: u64);
    fn trigger_redraw(&self) {}
}

#[async_trait]
pub trait TerminalSessionStore: Send + Sync {
    async fn get_terminal(
        &self,
        session_id: &str,
        terminal_id: &str,
    ) -> Option<Arc<dyn TerminalSession>>;
}
```

`api/control.rs`, moved from `src/service/ports.rs`, beside the lease values it returns:

```rust
#[async_trait]
pub trait TerminalControl: Send + Sync {
    async fn claim(&self, session_id: &str, screen_id: &str, steal: bool) -> ControlClaim;
    async fn verify(&self, session_id: &str, control_token: &str) -> bool;
    async fn holder_screen_id(&self, session_id: &str) -> Option<String>;
    async fn release(&self, session_id: &str, control_token: &str) -> bool;
    fn subscribe(&self) -> broadcast::Receiver<ControlChange>;
}
```

`api/kinds.rs`, moved from `src/bridge.rs`: `pub const MAIN_TERMINAL_ID: &str = "main";`

`api/login_shell.rs`, new:

```rust
/// Which shell a login terminal of an OS user runs.
pub trait LoginShells: Send + Sync {
    fn login_shell_for(&self, os_user: &str) -> String;
}
```

Doc links into the implementation (`crate::bridge`, `TerminalSessionService::watch_terminal_control`) become plain text.

### 2. The implementation: `tddy-terminal-rpc`

- `src/session.rs` is deleted. `lib.rs` drops `pub mod session` and the names `TerminalSession`, `TerminalSessionStore`
  and `TerminalControl` from its re-exports; `bridge` no longer exports `MAIN_TERMINAL_ID`. `lib.rs` keeps
  `pub use tddy_terminal_rpc_api::api`, so users of the implementation name `tddy_terminal_rpc::api::…`.
- `bridge.rs`, `service.rs`, `service/ports.rs` and `service/control_relay.rs` import from the api, `bridge.rs` with
  `unsized_screen_refusal` too.
- `src/login_shell.rs` gains `pub struct OsLoginShells;`, whose `LoginShells` calls `login_shell_for`. That function, with
  its passwd and `$SHELL` reads, stays, and `StartTerminalSession` still calls it.

### 3. Callers whose row is cut

Every use of the crate, tests included (`git grep tddy_terminal_rpc`):

| Crate | File | Uses | Becomes |
|---|---|---|---|
| `tddy-daemon-rpc` | `src/exec_tool.rs`, `src/exec_tool/project_home/daemon_home.rs` | `TerminalControl` | api |
| | `src/exec_tool/project_home/terminal.rs` | `MAIN_TERMINAL_ID`, `TerminalSessionStore`, `ControlClaim` | api |
| | `src/exec_tool/project_home/turn.rs` | `MAIN_TERMINAL_ID`, `TerminalSession`, `TerminalSessionStore` | api |
| | `src/exec_tool/watch_wake.rs` | `MAIN_TERMINAL_ID`, `TerminalSessionStore` | api |
| | `tests/orchestrator_delivery_acceptance.rs` | `ControlClaim` | api |
| `tddy-agent-launch` | `src/remote_agent_launch/target_tmux_tab.rs` and its `tests.rs` | `TmuxSession` | api (already there) |
| | `src/opencode_cli_spawn/restore_tabs/roster.rs` | `service::TMUX_KIND` | api (already there) |
| | `restore_tabs/roster.rs` (1 call), `roster/wrapped_tabs.rs` (2 calls) | `login_shell_for` | the port, step 4 |

Both `BUILD.bazel` files name `//packages/tddy-terminal-rpc/api:api` instead of the crate. Their `Cargo.toml` keep the
dependency, as `tddy-cli-sessions` does; the comment in `tddy-agent-launch`'s names the port.

### 4. Injecting the login shell

- `RosterRestore` and `LaunchSessions` gain `login_shells: Option<Arc<dyn LoginShells>>` (a reference in the first).
  `on_resume.rs` passes it on. `RosterRestore` gets a method `login_shell(&self) -> anyhow::Result<String>` that the three
  call sites use. Without the port it is an error that names `DaemonSessionHost::with_login_shells`; the restore then
  reports the tab as dropped with that reason. It is asked only for a shell tab, a jailed shell tab or a jailed agent tab,
  at the moment `login_shell_for` is called today.
- `tddy-session-lifecycle`: `HostInstalls` (`svc_host_groups.rs`) holds it, `None` until installed;
  `svc_terminal_ports.rs` gains `with_login_shells(self, Arc<dyn LoginShells>) -> Self`; `handler_state.rs` fills
  `LaunchSessions`, whose only literal is there.
- `tddy-daemon/src/runtime/mount.rs`: `.with_login_shells(Arc::new(tddy_terminal_rpc::login_shell::OsLoginShells))` in the
  host's builder chain.

### 5. Paths only

| Crate | Files |
|---|---|
| `tddy-session-lifecycle` (keeps P312) | `svc_activity_ports/orchestrator_presence.rs`, `svc_terminal_ports.rs`, `session_dir_recorded_history.rs`, `terminal_session_adapter.rs`; tests `claude_cli_tmux_reattach_acceptance`, `cli_harness_tmux_acceptance`, `resume_tab_roster_acceptance`, `sandbox_terminal_parity_acceptance`, `sandbox_tab_support/mod.rs` |
| `tddy-session-lifecycle/whole/jail-tests` | `sandbox_shell_tab_jail_linux` |
| `tddy-coder` (keeps P82) | `session_participant/terminal_manager.rs`, `terminal_session_adapter.rs`, `terminal_session_service.rs`; test `two_server_parity_acceptance` |
| `tddy-terminal-rpc` | tests `bridge.rs`, `support/mod.rs` |

## Suites

No suite moves.

- Two suites restore a shell or a jailed tab, so their hosts install `OsLoginShells`: `resume_tab_roster_acceptance`
  (`resume_roster_support/mod.rs`) and `remote_target_session_acceptance` (`agent_registry_support/mod.rs`, `a_session_host`,
  which suites of `whole/tools-cli-tests` and `whole/wiring-tests` share). They may name it: P312 stands and the two parts
  are wiring. Their assertions stay.
- `close_session` also resumes a session with a tab beside `main`, a tmux-wrapped agent, which never asks for a login
  shell. No other suite of `tddy-session-lifecycle`, `tddy-daemon-rpc` or `tddy-daemon` both names a tab and resumes
  (by a search of their sources; `/green` confirms it with the test run).
- New in `tddy-agent-launch`, beside `restore_tabs/tests.rs`: a shell tab restored without the port is an error naming the
  builder.

## Decisions

- **P312 is left out.** Production is three things: the port traits and launch values, which could move; the generated
  `LaunchNode`, which needs a contract part for `terminal_session.proto` and its two codegen passes; and building
  `TerminalSessionServiceImpl`, which belongs in `tddy-daemon` and is also used by `session_room_roster`. The tests decide
  it: 45 of the crate's 121 suites, about 28,400 lines with their fixtures, drive the real service through
  `terminal_session_service()`. They would have to move to a wiring part, which may hold 10,000 lines. That is a
  cascade of its own. **n45b** (terminal service assembly): the contract part, the remaining ports and values in the api,
  the service built in `tddy-daemon`, and the suites in new wiring parts.
- **A port for the login shell, not a library.** It reads the passwd database and `$SHELL`, and a library does no I/O.
  Rejected: moving the function to `tddy-daemon-kernel/privilege`, which would add I/O to a library; and passing the
  resolved shell in, which would do the lookup on every resume, also with no tab to restore.
- **`tddy-daemon` installs it, not `handler_state.rs`.** The lifecycle may still name the implementation, but a new use of
  it would only grow n45b. Same form as #1615 and #1617.
- **`Option` with an explicit error, no default.** Falling back to `/bin/bash` would open the wrong shell silently.
- **The moved names are not re-exported at their old paths.** This is why step 5 exists; it is import lines only.
- **`snapshot_and_subscribe` stays a default method of `TerminalSession`.** It calls the function that is already in the
  api, over the value's own capture.
- **`tddy-cli-sessions` keeps its own `MAIN_TERMINAL_ID`.** Joining the two constants is not needed for a row.
- **Contract self-review:** every use in the callers of P33 and P150 has a line in step 3, and each is either in the api
  after step 1 or behind the port of step 4. Neither row cascades. Nothing was built.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P33.json` and `P150.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
