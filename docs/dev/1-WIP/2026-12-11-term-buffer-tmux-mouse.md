# Changeset: Wheel inside tmux behaves as it does without tmux

**Date**: 2026-12-11
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: [#1218](https://github.com/uppin/tddy-coder/pull/1218) — `feature/term-buffer/tmux-mouse`
**Complexity**: 4 — three packages (tddy-cli-sessions, tddy-agent-launch, tddy-terminal-web); a spawned-process seam (real tmux) with integration tests; an unsettled tmux mechanism for history-limit on the first pane; `tmux.rs` already over the 500-line budget

## Initial Discovery

[2026-12-11-term-buffer-tmux-mouse-initial-discovery.md](./2026-12-11-term-buffer-tmux-mouse-initial-discovery.md)

## Prerequisites

| Entry | Verdict | Note |
|---|---|---|
| [2026-11-03-detached-tmux-agent-output-is-not-recorded.md](../todo/2026-11-03-detached-tmux-agent-output-is-not-recorded.md) | ℹ Answered (partly) | What a detached agent prints lives only in tmux's scrollback; this node raises that scrollback from the server default (2000) to 10,000 lines for tddy-created sessions. The recording gap itself is not closed. |
| [2026-11-28-agent-launch-tmux-tests-red-on-macos.md](../todo/2026-11-28-agent-launch-tmux-tests-red-on-macos.md) | ⚠ During | Real-tmux tests in `tddy-agent-launch` are known red on macOS; put this node's real-tmux tests in `tddy-cli-sessions` (whose `tests/tmux_clipboard.rs` harness runs on a private `TMUX_TMPDIR`) and keep the `tddy-agent-launch` part to a string test of the shell fragment. |
| `packages/tddy-cli-sessions/src/tmux.rs` size | ⚠ During | ~656 production lines (997 with tests, `#[cfg(test)]` at line 657) — over the 500 budget with no code-issue record. This node grows it; being standalone, its `/pr-wrap` step 3.5 decomposes it (e.g. a `tmux/options.rs` beside `tmux/pane.rs`). |
| `packages/tddy-cli-sessions/docs/code-issues/` (`complexity-pty-spawn-spawn-tool-on.md`, `oversized-file-pty-spawn.md`) | — Unrelated | `pty_spawn.rs` is not touched. |

## Affected Packages

- **tddy-cli-sessions**: [README.md](../../../packages/tddy-cli-sessions/README.md) — tmux option builders and their application to tddy-created sessions
  - [module-layout.md](../../../packages/tddy-cli-sessions/docs/module-layout.md) — `tmux` module layout if split
- **tddy-agent-launch**: [README.md](../../../packages/tddy-agent-launch/README.md) — target tmux tab shell fragment
- **tddy-session-lifecycle**: tmux-new tab start (`svc_terminal_ports/recorded_tabs.rs::start_tmux_new_tab`) — calls `ensure_tmux_new_tab_session` and attaches with `tmux_attach_argv` instead of `new-session -A` (decided in the contract)
- **tddy-terminal-web**: [xterm-engine.md](../../../packages/tddy-terminal-web/docs/xterm-engine.md) — `macOptionClickForcesSelection: true`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-11-tmux-mouse-scroll.md](../../ft/daemon/1-WIP/PRD-2026-12-11-tmux-mouse-scroll.md)
- [docs/ft/daemon/terminal-sessions.md](../../ft/daemon/terminal-sessions.md), [docs/ft/daemon/claude-cli-session.md](../../ft/daemon/claude-cli-session.md), [docs/ft/daemon/session-liveness.md](../../ft/daemon/session-liveness.md), [docs/ft/web/web-terminal.md](../../ft/web/web-terminal.md)

## Summary

tmux sessions tddy creates get `mouse on` and `history-limit 10000` (first pane included), on the host
and on Coder/SSH targets. The browser then reports the wheel to tmux, and tmux forwards it to a
mouse-tracking program or scrolls its own history — the same as a terminal without tmux. On macOS
Option-drag forces the browser's own selection.

## Background

With tmux's default `mouse off`, the browser sees tmux's alternate screen without mouse tracking and
turns the wheel into arrow keys; Claude reads those as prompt history. Operator decisions
(2026-12-11): tddy-created sessions only, 10,000 lines, Option-drag on macOS.

## Responsibility

- `packages/tddy-cli-sessions/src/tmux.rs` (or a split-out `tmux/options.rs`):
  - `pub const TDDY_TMUX_HISTORY_LIMIT: u32 = 10_000;`
  - `pub fn mouse_on_args(name: &str) -> Vec<String>` — `set-option -t =<name>: mouse on` (session option; the bare `=<name>` target is refused by `set-option` on tmux 3.6a — see discovery).
  - `pub fn history_limit_args(name: &str, lines: u32) -> Vec<String>`.
  - The mechanism that makes `history-limit` hold for the **first** pane of a session tddy creates (a later `set-option` only reaches panes created afterwards — probe in discovery). Candidates, decided and pinned in the contract by a real-tmux test: a placeholder first window that is replaced by the agent's window once the session carries the option, or one tmux command sequence that sets the option before the agent's pane exists. Raising the server's **global** value is ruled out.
  - In `src/tmux/session_options.rs` (re-exported from `tmux`): `TDDY_BOOT_WINDOW`, `tddy_session_creation_steps(name, worktree, command)`, `create_tddy_tmux_session(os_user, name, worktree, command)` (replaces the bare `new-session -d` inside `start_agent_tmux_session`), and `ensure_tmux_new_tab_session(os_user, name, worktree) -> Result<bool, TmuxError>` for tmux-new tabs.
  - Applied in `start_agent_tmux_session` (main agent, agent tabs, restored agent tabs — every caller listed in discovery) and to tmux-new tabs **when tddy creates the session** (a `new-session -A` that attaches to an existing session must not change it).
- `packages/tddy-agent-launch/src/remote_agent_launch/target_tmux_tab.rs`: `target_tddy_tmux_session_fragment(name, inner)` makes the session with tddy's options only when none lives; `target_tmux_tab_command` and `target_agent_tmux_tab_command` run it, then attach.
- `packages/tddy-terminal-web/src/engine/xtermTerminalOptions.ts`: `xtermTerminalOptions(options)` — the xterm `Terminal` options, `macOptionClickForcesSelection: true` among them; `xtermEngine.open` constructs the terminal from it.
- Doc updates at wrap: `docs/ft/daemon/terminal-sessions.md` (*tmux tabs*: the narrowed "no option changed" rule), `claude-cli-session.md` (*Fullscreen renderer*: inside tmux), `web-terminal.md` (selection with mouse-tracking programs).

## Boundaries

- Does **not** change any option on a tmux session tddy did not create (attach tabs to the user's own sessions), and never a server-global option beyond the existing `set-clipboard` rule.
- Does **not** change the browser's wheel routing, the live scrollback (n1), or terminal state/views (n3).
- Does **not** touch the capture ring, the recording or the history RPC.
- No new crate or npm dependency.

## Placement

**Streak:** `#term-buffer` — n2 of 3
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it. Shares one line of `xtermEngine.ts` (the Terminal options object) with the stack's files — a small merge conflict at most, not a dependency.

## Dependencies

This PR depends on no other node of the streak.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| — | — | — | — |

## Draft PR contract

The first push publishes `TDDY_TMUX_HISTORY_LIMIT`, `mouse_on_args`, `history_limit_args`, the
session-configuring function, the changed tab/target entry points with their final signatures (bodies
`// TODO(tmux-mouse): implement`), and every test below failing for this node's missing
implementation. The history-limit mechanism is chosen in the contract commit and its choice recorded
under *Decisions*.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — standalone; its tests drive real tmux on a private socket directory and a string fragment, and one engine-options test.
**Concurrent with:** n1 `live-scrollback` (#1216)
**Blocks:** nothing

    n1 ⇒ n3      (n2: standalone)

## Scope

- [ ] `mouse on` on every tmux session tddy creates (main agent, agent tabs, restored agent tabs, tmux-new tabs it creates, target tabs it creates)
- [ ] `history-limit 10000` effective on the first pane of those sessions
- [ ] Sessions tddy does not create are left untouched
- [ ] Target fragment sets both options
- [ ] Option-drag forces selection on macOS
- [ ] `tmux.rs` decomposed under the 500-line budget at wrap
- [ ] Feature doc updates

## Technical Changes

### State A

- Only three options are ever set: `allow-passthrough on` (window), `remain-on-exit on` (window), `set-clipboard on` (server, only from `external`). `mouse` and `history-limit` are never set (discovery Exploration 1, Q1).
- `start_agent_tmux_session` (`tmux.rs:369-411`): `new-session -d` → optional `remain-on-exit` → `enable_tmux_clipboard` (logged on failure) → `pane_pid`.
- tmux-new tab: `tmux_new_session_argv` → `new-session -A -s <name> -c <worktree>`, run as the tab's PTY program (`recorded_tabs.rs:147-160`); attach tab: `tmux_attach_argv` (`recorded_tabs.rs:141`).
- Target tab: `target_tmux_tab_command` → `exec tmux -T clipboard new-session -A -s <name> [inner]`; `target_tmux_clipboard_fragment` sets clipboard options (`target_tmux_tab.rs:88-120`).
- xterm `Terminal` options: cols, rows, fontSize, fontFamily, theme, scrollback, `allowProposedApi` (`xtermEngine.ts:84-95`).
- Real-tmux harness: `tddy-cli-sessions/tests/tmux_clipboard.rs` (private `TMUX_TMPDIR`, `run`, `pane_text`, copy-mode via `send-keys -X`).

### State B

- tddy-created sessions carry `mouse on` and a `history_limit` of 10,000 on every pane, first included.
- SGR wheel input on the tmux client: a pane whose program tracks the mouse receives the report; any other enters copy-mode and scrolls tmux history (tmux's default `WheelUpPane` binding).
- xterm `Terminal` constructed with `macOptionClickForcesSelection: true`.

### Delta

| Package | Change |
|---|---|
| tddy-cli-sessions | option builders + session configuration in `tmux.rs` (split at wrap); new `tests/tmux_mouse.rs` |
| tddy-agent-launch | target fragment; unit tests beside it |
| tddy-session-lifecycle | tmux-new tab start, only if the contract decides the tab path must create the session first |
| tddy-terminal-web | one xterm option; a component test |

## Implementation Milestones

- [ ] Option builders + unit tests
- [ ] History-limit mechanism proven on real tmux
- [ ] Applied at every tddy-created session start; integration tests pass
- [ ] Target fragment
- [ ] Engine option
- [ ] Docs; `tmux.rs` split

## Testing Plan

- **Real tmux, private socket directory** (`TMUX_TMPDIR` temp dir, the `tmux_clipboard.rs` pattern) in `tddy-cli-sessions` — the behaviour is tmux's, so only real tmux proves it. Readiness by polling a tmux format (`eventually`) on state, never a sleep.
- Wheel input is written to the **tmux client** the way the browser's bytes arrive (an attached client in a PTY, or `send-keys -M` / an SGR sequence on the client) — the contract picks the closest-to-production seam and says why.
- String-level unit tests for argv builders and the target shell fragment.
- One bun test of the xterm options builder for the engine option (see *Decisions*).

## Acceptance Tests

**6e approved by the orchestrator, operator AFK — for operator review** (2026-12-12). Each test below fails on the contract commit for this node's missing implementation; the two marked *guard* pass today and must keep passing. Validated before committing: with `mouse on` set by a scratch patch (reverted), the mouse tests pass — so they discriminate.

`packages/tddy-cli-sessions/tests/tmux_mouse.rs` (real tmux, private `TMUX_TMPDIR`):
1. `mouse_on_args_target_the_session_exactly` — `set-option -t =<name>: mouse on`.
2. `history_limit_args_carry_the_limit`.
3. `an_agent_tmux_session_has_mouse_on`.
4. `an_agent_tmux_sessions_pane_keeps_ten_thousand_lines_of_history` — on the agent's own pane (red: 2000).
5. `the_client_asks_the_browsers_terminal_for_sgr_mouse_reports` — the attached client emits DECSET 1006 to the browser's terminal; this is the decisive fact (without it the browser turns the wheel into arrows).
6. `a_wheel_up_over_a_program_that_does_not_track_the_mouse_enters_copy_mode` — `#{pane_in_mode}` = 1.
7. `a_wheel_up_over_a_program_that_tracks_the_mouse_reaches_the_program` — *guard*: passes today too (with the mouse off tmux forwards a raw SGR report as input; the browser just never sends one then).
8. `a_session_tddy_did_not_create_keeps_its_own_mouse_setting_when_attached` — *guard*.
9. `a_tmux_new_tab_that_creates_its_session_gives_it_tddys_options` — via `ensure_tmux_new_tab_session`.
10. `a_tmux_new_tab_on_an_existing_session_changes_nothing`.

`packages/tddy-agent-launch/src/remote_agent_launch/target_tmux_tab/tests.rs` (unit):
11. `a_target_session_is_made_with_tddys_options_only_when_none_lives` — guard, then history before the window, mouse on.
12. `a_target_session_made_for_an_agent_runs_the_agent_in_its_window`.
13. `a_tmux_tab_on_a_target_makes_its_session_with_tddys_options_before_attaching`.
14. `an_agent_tab_on_a_target_makes_its_session_with_tddys_options`.

`packages/tddy-terminal-web/src/engine/xtermTerminalOptions.test.ts` (bun):
15. `forces the browser's own selection on an Option-drag on macOS`.
16. `keeps the grid, font size and scrollback it was given`.
17. `leaves out an option it was not given, so xterm keeps its default`.

Red run on the contract: `tmux_mouse` 8 failed / 2 guards passed; agent-launch target tests 4 failed / 14 existing passed; bun 3 failed (engine boundary still green). Baseline before the surface: `tmux_clipboard` 5/5, `cargo build -p tddy-agent-launch` ok.

**Existing tests that encode the replaced behaviour** — `/green` updates them, it does not keep them: `a_tmux_tab_runs_new_session_attaching_or_making_it_in_the_worktree_through_the_login_shell`, `a_tmux_tab_running_a_command_passes_it_as_the_new_sessions_command`, `an_agent_tab_creates_or_attaches_with_clipboard_forwarding_enabled` (exact strings of `new-session -A` / `new-session -d`).

## Technical Debt & Production Readiness

_(populated during development)_

## Decisions & Trade-offs

- **tddy-created sessions only** (operator, 2026-12-11) — consistent with "the user's `~/.tmux.conf` is never touched".
- **10,000 lines** of tmux history (operator).
- **Option-drag on macOS + Shift-drag everywhere** for the browser's own selection; plain drag is tmux copy-mode, copied out through the existing OSC 52 forwarding (operator).
- **Session-scoped `mouse`** verified on tmux 3.6a (discovery Exploration 3).
- **`history-limit` mechanism: a placeholder first window** (decided in the contract, probed on 3.6a): `new-session -d -s <name> -n tddy-boot …placeholder…` → `set-option -t =<name>: history-limit 10000` → `set-option -t =<name>: mouse on` → `new-window -t =<name>: -c <worktree> -- <command>` → `kill-window -t =<name>:tddy-boot`. The agent's window ends up at index 1 (or the user's `base-index` + 1); every existing target is `=<name>:` (the current window), so nothing depends on index 0. Setting the server's global value around `new-session` was rejected: it touches the user's server.
- **tmux-new tabs** stop using `new-session -A` (create-or-attach cannot say which happened): `ensure_tmux_new_tab_session` creates the session with tddy's options only when none lives, then the tab attaches with `tmux_attach_argv`.
- **Option-drag is pinned at the options builder** (`xtermTerminalOptions`, a new engine file allowed by the engine boundary): the selection behaviour itself is xterm.js's and differs by platform, so a Cypress drag test would branch on the OS.
- **Clippy gate on this branch is blocked by a pre-existing master error** in `tddy-session-activity` (unused `tddy_fs::Fs` import) when `-D warnings` reaches it; not this node's.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

## Validation Results

- **Host disk ran out mid-green** (2026-12-12, ~02:00): `/mnt/data` hit 100% during the `tddy-session-lifecycle` full-package build; the run was paused and the gate narrowed to the targets the change reaches (orchestrator-directed). The full package run is left to CI.
- Real tmux 3.6a, scoped runs on the branch:
  - `cargo test -p tddy-cli-sessions --test tmux_mouse` — **10 passed, 0 failed** (all acceptance tests 1–10, both guards included).
  - `cargo test -p tddy-agent-launch` — **all targets, 0 failed** (667+ tests; the updated exact-string and recording-stand-in tests included).
  - bun `xtermTerminalOptions.test.ts` + `engineBoundary.test.ts` — **5 passed, 0 failed**.
  - `cargo test -p tddy-session-lifecycle --lib` — **196 passed, 0 failed**.
  - `cargo test -p tddy-session-lifecycle --test tmux_new_session_acceptance` — **5 passed, 0 failed** (the tmux-new tab path: creates with tddy's options, attaches to an existing one).
  - `cargo test -p tddy-session-lifecycle --test claude_cli_tmux_session_acceptance` — **13 passed, 0 failed** (the agent-in-tmux path end to end).
- Clippy `-D warnings`: `tddy-cli-sessions` ✅, `tddy-agent-launch` ✅. `tddy-session-lifecycle` **not run** — host disk fell to 3.2 GiB (under the orchestrator's 8 GiB pause line) after the two runs above; its dep chain also reaches `tddy-session-activity`, whose pre-existing unused `tddy_fs::Fs` import blocks `-D warnings` on master (not this node's). `cargo fmt` applied.

## TODO

- [x] Record initial discovery (`2026-12-11-term-buffer-tmux-mouse-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (6e approved by the orchestrator, operator AFK — for operator review)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-cli-sessions`, `./test -p tddy-agent-launch`, the one Cypress spec) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-cli-sessions -p tddy-agent-launch -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
