# 2026-12-03 — useCreateSessionPaneState.tsx crossed the 500-line budget

**Category:** Deferred refactor
**Source:** PR #1103 (`#target-key` 2/3, forward-agent-checkbox) — `/pr-wrap` step 3.5, file-length gate

The New-session form's forwarding wiring — the `useForwardSshAgentToggle` call feeding
`sessionTarget`, the `forwardSshAgent` form field and its return entry — grew
`packages/tddy-session-create-web/src/useCreateSessionPaneState.tsx` from 494 to 502 production
lines, past the 500 budget. The developer consented to deferring the split at the wrap
(2026-12-03): the hook's wiring is one hook call, one form field and one return entry, while a
decomposition means restructuring a hook every pane consumer reads, under test constraints that
forbid the full before/after Cypress runs a mechanical move needs — and the dependent node #1104
was waiting on this branch.

No other open `#target-key` node touches the file (checked #1104's own commits against this
branch on 2026-12-03: they touch `tddy-session-web` only), so the split can land without meeting
an in-flight diff.

**Recommendation:** the file is one hook assembling the whole form; the natural seams are the
catalog/branch loading state and the placement wiring, each already delegated to sub-hooks —
extract one more cohesive block (e.g. the assembled `form` value bag or the orchestrator/name
state) rather than shaving lines. Prove the seam with the package's component suite after the
move; the file is 7 lines over, so a small extraction suffices.
