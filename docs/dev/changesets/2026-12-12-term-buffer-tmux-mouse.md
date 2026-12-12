# 2026-12-12 — Wheel inside tmux behaves as it does without tmux

**Type:** Feature
**PR:** [#1218](https://github.com/uppin/tddy-coder/pull/1218) (`feature/term-buffer/tmux-mouse`, `#term-buffer` 2/3, standalone on `master`)

tmux sessions **tddy creates** — the main agent's `tddy-<session>`, agent tabs
`tddy-<session>-<terminal>`, restored agent tabs, tmux-new tabs, and the tmux sessions the target
tabs make on a Coder/SSH target — are created with tmux `mouse on` and a `history-limit` of 10,000
lines, first pane included. tmux then turns SGR mouse reporting on at its client (the browser's
terminal, DECSET 1006) and hands a wheel report to a pane program that tracks the mouse (Claude's
fullscreen renderer), or scrolls its own history in copy-mode over one that does not (a shell) —
the same as without tmux. Sessions tddy did not create are never changed, and no server-global
option beyond the existing `set-clipboard` rule is set.

**Mechanism** (decided in the contract, probed on tmux 3.6a): tmux applies `history-limit` only to
panes created after it is set, so a session is born on a placeholder window (`tddy-boot`), given
the two options, then given the window that runs the agent, and the placeholder is killed —
`tddy_cli_sessions::tmux::tddy_session_creation_steps` / `create_tddy_tmux_session` on the host,
the same sequence as a guarded shell fragment (`target_tddy_tmux_session_fragment`) on a target,
where no tddy binary runs. tmux-new tabs stop using `new-session -A` (create-or-attach cannot say
which happened): `ensure_tmux_new_tab_session` creates the session with the options only when none
lives, and the tab attaches with `tmux_attach_argv`. In the browser,
`xtermTerminalOptions` builds the `Terminal` options with `macOptionClickForcesSelection: true` —
inside a mouse-tracking program a plain drag belongs to the program, and Option-drag (macOS) or
Shift-drag (everywhere) forces the browser's own selection; a tmux copy-mode copy reaches the
viewer through the existing OSC 52 forwarding.

**Restructure** (the 500-production-line gate at wrap): `tddy-cli-sessions`'s `tmux.rs`
(656 production lines) split — the session operations moved by `tddy-tools restructure` into
`tmux/session.rs` (247), leaving `tmux.rs` at 398; `tddy-session-lifecycle`'s `recorded_tabs.rs`
(503, pushed past 500 by this PR) split — `WrappingTmux` / `wrapping_tmux` moved into
`recorded_tabs/wrapping.rs` (29), leaving it at 481. Both plans deep-checked clean, applied with
their compile gates green, `restructure verify --against HEAD` accounting for every statement, and
the comment-line multiset unchanged.

**Deferred, not done here:** the target **main** agent's tmux session
(`remote_agent_launch.rs::remote_agent_tmux_command`) still starts with plain `new-session -A` —
outside this changeset's planned Responsibility — recorded as
`docs/dev/todo/2026-12-12-target-main-agent-tmux-session-lacks-tddys-options.md`.

**Verification:** real tmux 3.6a on a private `TMUX_TMPDIR` — `tddy-cli-sessions` `tests/tmux_mouse.rs`
10/10 (mouse on, 10,000 lines on the agent's own pane, DECSET 1006 to the browser's terminal,
copy-mode over a non-tracking program, wheel reaching a tracking program, an unowned session left
alone, tmux-new create/leave-alone); `tddy-agent-launch` all targets 0 failed (the target fragment
unit tests included); bun engine tests 5/5. Scoped to the touched packages on the dev host;
`tddy-session-lifecycle`'s own test run is CI's.

**Backlog delta:** [2026-11-03-detached-tmux-agent-output-is-not-recorded](../todo/2026-11-03-detached-tmux-agent-output-is-not-recorded.md)
answered partly (the 10,000-line history) and stays open; the target main gap is a new
[2026-12-12 entry](../todo/2026-12-12-target-main-agent-tmux-session-lacks-tddys-options.md).
