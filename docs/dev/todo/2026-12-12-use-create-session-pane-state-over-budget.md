# 2026-12-12 — `useCreateSessionPaneState.tsx` is over the 500-line budget

**Category:** Deferred work (oversized file)
**Source:** `docs/dev/changesets/2026-12-12-target-tmux-default-web.md` (`#target-tmux-default` 2/2,
PR [#1226](https://github.com/uppin/tddy-coder/pull/1226))

`packages/tddy-session-create-web/src/useCreateSessionPaneState.tsx` — the New-session pane's state
hook — sat at 502 production lines before #1226 and grew to 506 (the target label the missing-tmux
prompt names, and the toggle's target-following default). The file-length gate's standing record
lives at
`packages/tddy-session-create-web/docs/code-issues/oversized-file-use-create-session-pane-state.md`.

**Why deferred.** The breach is pre-existing — the file crossed the budget before this record
existed — and this PR's growth is 4 lines. A mechanical split of a 500-line hook inside a stacked
PR whose changeset owns a behaviour change would bloat the diff the reviewer reads and cascade
conflicts through the surface the stack's neighbours share. **Deferred with the operator's explicit
consent (2026-12-12, back channel): record and defer; decompose in a follow-up after the
`#target-tmux-default` stack lands.**

**What remains.** Decompose the hook along its state clusters into per-concern hooks beside
`useCreateSessionPlacement`, keeping `useCreateSessionPaneState` as the composition root under 500
production lines, gated by the package's component specs and `bun test src`.
