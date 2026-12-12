# 2026-12-12 — The wheel inside tmux behaves as it does without tmux

Every tmux session **tddy creates** — the main agent's `tddy-<session>`, agent tabs, restored
agent tabs, tmux-new tabs, and the tmux sessions the target tabs make on a Coder/SSH target — is
created with tmux `mouse on` and a `history-limit` of 10,000 lines (first pane included, via a
placeholder window tmux applies the limit through). tmux then turns SGR mouse reporting on at the
browser's terminal and hands the wheel to a program that tracks the mouse (Claude) or scrolls its
own history in copy-mode over one that does not — the same as without tmux. Sessions tddy did not
create are left untouched, and `~/.tmux.conf` never is.

In the browser, inside a mouse-tracking program a plain drag belongs to the program; the browser's
own selection is forced with **Shift-drag**, and on macOS additionally **Option-drag**.

PRDs: [Terminal sessions § tmux terminals](../terminal-sessions.md#tmux-terminals),
[Claude CLI session § Fullscreen renderer](../claude-cli-session.md#fullscreen-renderer),
[Web terminal](../../web/web-terminal.md).
