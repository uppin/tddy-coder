# 2026-12-12 — Target sessions run in tmux by default (web prompt)

**Type:** Feature

The New-session form's tmux choice is the tri-state n1's `BoolValue` binding carries
(`#target-tmux-default` 2/2): the form state is `undefined` until the operator touches the toggle,
and renders then by the daemon's default — on for a start naming a target (the pane's
`sessionTarget`, a Coder workspace or SSH host), off on this host — while an explicit on or off
renders and sends as chosen across target changes. `createSessionRequest`'s `runInTmuxChoice` maps
it one-to-one onto `StartSessionRequest.run_in_tmux`: unset stays absent, `false` and `true` go out
as chosen, and the sandbox, the jailed codebase and a split placement still send an explicit
`false`, which the daemon admits there. On the daemon's missing-tmux refusal — a
`FAILED_PRECONDITION` naming tmux, on a start whose request did not carry the explicit off — the
pane prompts with the target named (the derived host's own label, or the wire target's alias or
workspace when the entry carries none): **Start without tmux** re-runs the refused attempt's own
creation once with `run_in_tmux = false`, **Cancel** starts nothing and leaves the form as filled,
and any other refusal keeps rendering as it always has, never prompting. See
[Session drawer](../ft/web/session-drawer.md). Part of
[#1226](https://github.com/uppin/tddy-coder/pull/1226) (`#target-tmux-default` 2/2); the daemon
side is n1's (#1225).
