# 2026-12-05 — The PR-Stack poll caps its round at four and backs off on refusals

**Type:** Fix · **PR:** #1137 (`#bounds` 5/13)

`useQueryBranch` sends each poll round through `mapInFlightCapped` with
`QUERY_BRANCH_MAX_IN_FLIGHT` (4): a round never has more than four `QueryBranch` calls in flight
at once. `paceAfterRound` (`src/queryBranchPacing.ts`) keeps a refused or failed branch's
previous fingerprint, so it never counts as a change; a round with any refusal counts as
unchanged and advances the `nextQueryBranchDelayMs` backoff. Bun pacing tests pin the cap and
the refusal-aware pacing; Cypress `PrStackPollThrottleAcceptance` (3/3) is the regression gate.

Cross-package account: [docs/dev/changesets/2026-12-05-bounds-querybranch-pacing.md](../../../../docs/dev/changesets/2026-12-05-bounds-querybranch-pacing.md).
