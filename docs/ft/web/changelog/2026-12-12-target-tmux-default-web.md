# 2026-12-12 — Target sessions run in tmux by default (web prompt)

The New-session form now shows the daemon's tmux default: for a start naming a target (a Coder
workspace or an SSH host), the **Run the agent in tmux** toggle renders on until the operator
touches it, and an untouched choice sends no `run_in_tmux` at all — the daemon's own default
(`#target-tmux-default` 2/2). An explicit off goes out only when the operator turned the toggle
off, and the sandbox, the jailed codebase and a split placement still send an explicit off as
before. When the daemon refuses a target start because the target has no tmux
(`FAILED_PRECONDITION` naming tmux, on a start that did not opt out), the form offers the choice
instead of the raw refusal: **Start without tmux** re-runs the identical start once with
`run_in_tmux = false`, and **Cancel** starts nothing and keeps the form as filled. Any other
refusal renders as before and never prompts. See [Session drawer](../session-drawer.md). Part of
[#1226](https://github.com/uppin/tddy-coder/pull/1226) (`#target-tmux-default` 2/2).
