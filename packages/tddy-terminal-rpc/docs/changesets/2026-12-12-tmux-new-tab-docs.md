# 2026-12-12 — The terminal service docs describe the tmux-new tab's ensure-then-attach start

**Type:** Documentation

`docs/terminal-session-service.md` now states what `TmuxNew { session }` does since the tddy
options landed: the name is validated, a tmux session by that name is ensured — created with
tddy's options when none lives, an existing one left as it is — and the client attaches with
`attach-session` instead of `new-session -A`.
