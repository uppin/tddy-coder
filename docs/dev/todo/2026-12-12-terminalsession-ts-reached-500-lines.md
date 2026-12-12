# 2026-12-12 — TerminalSession.tsx reached the 500-production-line budget

**Category:** oversized-file (budget: 500 production lines)
**Source:** `#term-buffer` 1/3 (PR #1216) — grew the file **484 → 500** production lines (the live
pane's `LIVE_SCROLLBACK` wiring, the `JumpToLivePill` render slot and the viewport-follow hook's
readiness state).

**Why deferred:** the stack's next node, `view-cap` (`#term-buffer` 2/2, branch
`feature/term-buffer/view-cap`), owns "cap rendered views" (and engine attach/detach), which lands in
this same file and in the engine files this PR touched. Restructuring `TerminalSession.tsx` here would
cascade the rename fallout through the dependent's diff (the `pr-stack` skill's per-PR cleanup rule),
so the split is deferred to a follow-up branch after the stack lands — consented by the orchestrator
in the `[W]` brief for exactly this case.

**What closing it takes:** after `#term-buffer` lands, decompose
`packages/tddy-terminal-web/src/TerminalSession.tsx` (candidate seams: the status-strip/chrome block,
the live/page pane pair with their affordances, the keyboard-affordance assembly), then re-measure —
the gate is 500 production lines.
