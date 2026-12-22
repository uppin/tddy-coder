# oversized-file: useCreateSessionPaneState.tsx

**Location:** `packages/tddy-session-create-web/src/useCreateSessionPaneState.tsx`
**Category:** oversized-file
**Detected:** 2026-12-12 — `/pr-wrap` step 3.5 file-length gate (#1226, `#target-tmux-default` 2/2);
a TypeScript file is counted whole (the budget is a non-test-source metric; there is no
`#[cfg(test)]` split to count to)
**Metrics:** **502 production lines** before #1226 · **506** after · budget 500 · 1.01× over
**Restructure:** not designed — the hook is one flat bag of `useState` calls with the derived
groups around them; the natural seams are the state clusters the file already works in (branch
fields, placement, agent selection, attachments), the shape `useCreateSessionPlacement` was
extracted in before it
**Status:** Open — detected 2026-12-12 at 502, a pre-existing breach the record was filed after;
#1226 grew it 502 → 506; split deferred to a follow-up after the `#target-tmux-default` stack
lands, **with the operator's consent recorded on the back channel, 2026-12-12** — **unclaimed**

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-12 | 502 → 506 | #1226 (`#target-tmux-default` 2/2): the target label the missing-tmux prompt names (the `sessionTargetLabel` destructure and the submit hook's `targetLabel` argument) and the toggle's target-following default (the `namesTarget` prop, with its comment). Not split: the breach is pre-existing (502 before this PR), the growth is 4 lines, and a mechanical extraction buried in this stacked PR would bloat the diff its reviewer reads — deferred with the operator's explicit consent |
| 2026-12-22 | 506 → 506 | #1281 (`#start-tab` 8/8) wrap re-measure: unchanged — the hand-off removed the submit hook's in-form progress state rather than this hook's, so the predicted shrink did not land here. Stack-shared file; split stays deferred to the post-stack sweep |

## What would close it

Split the flat hook along its state clusters into per-concern hooks beside
`useCreateSessionPlacement` (branch fields, names, placement wiring, the model/provider pair),
keeping `useCreateSessionPaneState` as the composition root under 500 production lines. The
package's component specs (`cypress/component/`) are the green gate, plus `bun test src`.
