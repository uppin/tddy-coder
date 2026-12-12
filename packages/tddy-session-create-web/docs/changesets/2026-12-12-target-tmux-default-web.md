# 2026-12-12 — Target sessions run in tmux by default (web prompt)

**Type:** Feature

The New-session form's tmux choice became the tri-state the daemon's `BoolValue` binding carries:
the form state is `undefined` until the operator touches the toggle, and renders then by the
daemon's default — on for a start naming a target (`sessionTarget`), off on this host — while an
explicit on or off renders and sends as chosen across target changes. `createSessionRequest`'s
`runInTmuxChoice` maps it one-to-one onto `StartSessionRequest.run_in_tmux`, and the pane's
missing-tmux prompt (`CreateSessionMissingTmuxPrompt`) answers the daemon's `FAILED_PRECONDITION`
refusal with the choice: **Start without tmux** retries once with `run_in_tmux = false`, **Cancel**
starts nothing. See [README.md](../README.md) and
[docs/dev/changesets/2026-12-12-target-tmux-default-web.md](../../../docs/dev/changesets/2026-12-12-target-tmux-default-web.md).
