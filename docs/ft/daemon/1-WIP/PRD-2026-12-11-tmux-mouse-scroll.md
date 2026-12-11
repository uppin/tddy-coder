# Wheel inside tmux behaves as it does without tmux - PRD

**Date**: 2026-12-11
**PRD Type**: Enhancement
**Streak**: `#term-buffer` — n2 `tmux-mouse` (branch `feature/term-buffer/tmux-mouse`)

## Affected Features

- **Primary Feature**: [Terminal sessions](../terminal-sessions.md) — *tmux tabs*: tmux sessions tddy creates get `mouse on` and `history-limit 10000`; "No tmux option on the user's server is changed" is narrowed to "…on a session tddy did not create".
- **Related Feature**: [Claude CLI session](../claude-cli-session.md) — *Fullscreen renderer*: inside tmux the wheel now reaches Claude as a wheel report.
- **Related Feature**: [Session liveness](../session-liveness.md) — tmux-wrapped agent tabs get the same options.
- **Related Feature**: [Web Terminal](../../web/web-terminal.md) — Option-drag forces the browser's own selection on macOS (Shift-drag everywhere).

## Summary

Every tmux session **tddy creates** — the main agent `tddy-<session>`, agent tabs
`tddy-<session>-<terminal>`, tmux-new tabs, and remote/target tmux tabs — is started with tmux
`mouse on` and a `history-limit` of 10,000 lines. Each layer then translates the mouse itself: the
browser reports the wheel to tmux (tmux turns mouse tracking on), and tmux forwards it to a program
that tracks the mouse (Claude) or scrolls its own history in copy-mode for one that does not (a
shell). The result is that tddy → tmux → program behaves like tddy → program. Sessions the user
created and tddy merely attaches to are left untouched.

## Background

Agents run inside tmux. With tmux's default `mouse off`, tmux enables no mouse tracking on its
client, so the browser sees tmux's alternate screen with no tracking and — as every terminal does —
turns each wheel step into Up/Down arrows. tmux passes the arrows to the pane, and Claude reads them
as prompt-history navigation: scrolling the agent in the browser rewrites the prompt instead of
scrolling the conversation. Outside tmux the same wheel would reach Claude as a wheel report. The
operator asked for each layer to translate the mouse intent itself so the two paths behave the same
(2026-12-11 interview), for tddy-created sessions only, with a 10,000-line tmux history, and with
native browser selection kept available through a modifier.

## Proposed Changes

### What's Changing

- tddy-created tmux sessions: session option `mouse on`; `history-limit 10000` in effect for the
  session's panes, including the first one.
- Remote/target tmux tabs (the shell fragment run on a Coder/SSH target) get the same two options.
- With mouse on, a plain drag selects in tmux copy-mode; the copy reaches the browser clipboard
  through the existing OSC 52 forwarding. The browser's own selection is forced with **Shift-drag**,
  and on macOS also **Option-drag** (xterm.js `macOptionClickForcesSelection`).

### What's Staying the Same

- Sessions tddy did not create (a tab attached to the user's own tmux session) — no option changed.
- The server-wide options tddy already manages (`set-clipboard`), `allow-passthrough`, `remain-on-exit`.
- The browser's wheel routing (the emulator's own) and the wire.

## Impact Analysis

### Technical Impact

`tddy-cli-sessions` (`tmux.rs`: option builders and their application in `start_agent_tmux_session`
and the tab session starts), `tddy-agent-launch` (target tmux tab shell fragment), one xterm.js option
in `tddy-terminal-web`. No proto change. tmux memory per agent pane rises to at most 10,000 lines.

### User Impact

Wheel over the agent scrolls Claude's conversation; wheel over a shell in a tmux tab scrolls tmux's
history (copy-mode, exited by scrolling back to the bottom or `q`). Drag-select copies through tmux;
Shift/Option-drag selects in the browser.

## Implementation Plan

One PR (`#term-buffer 2/3`), standalone on `master`: option builders and application in
`tddy-cli-sessions` with real-tmux integration tests, the target fragment in `tddy-agent-launch`,
and the engine option in `tddy-terminal-web`.

## Acceptance Criteria

- [ ] A tmux session started for an agent (main or tab) has `mouse on`; a session tddy did not create keeps its own value.
- [ ] The agent pane of such a session has a `history_limit` of 10,000.
- [ ] An SGR wheel-up written to the tmux client over a pane whose program does not track the mouse puts the pane into copy-mode.
- [ ] An SGR wheel-up over a pane whose program tracks the mouse reaches the program as a wheel report, and the pane stays out of copy-mode.
- [ ] The target tmux tab fragment sets the same two options on the session it creates.
- [ ] The browser terminal forces its own selection on Option-drag on macOS.

## References

### Affected Features (Complete List)

- [docs/ft/daemon/terminal-sessions.md](../terminal-sessions.md)
- [docs/ft/daemon/claude-cli-session.md](../claude-cli-session.md)
- [docs/ft/daemon/session-liveness.md](../session-liveness.md)
- [docs/ft/web/web-terminal.md](../../web/web-terminal.md)

### Related Documentation

- [packages/tddy-cli-sessions/docs/module-layout.md](../../../../packages/tddy-cli-sessions/docs/module-layout.md)
- [docs/dev/changesets/2026-11-25-tmux-clipboard-forwarding.md](../../../dev/changesets/2026-11-25-tmux-clipboard-forwarding.md)
