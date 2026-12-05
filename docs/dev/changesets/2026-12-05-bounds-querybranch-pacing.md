# 2026-12-05 — A busy QueryBranch lane slows the PR-Stack view down instead of keeping it at full rate

**Type:** Fix
**Streak:** #bounds 5/13 — PR #1137

## What changed

- **The daemon propagates a blocking-lane refusal.** In `tddy-daemon-rpc`, a worktree or remote
  leg of `QueryBranch` that the blocking lane refuses (`Unavailable`) fails the whole query as
  `Unavailable` (`degrade_unless_refused` in `src/work_queue/branch_reads.rs`). An empty leg for a
  branch nobody looked at is painted as "no worktree" or "no remote", so it is not a degradable
  answer. Other leg errors (a timeout, a git error) still degrade that leg alone, and a failed PR
  lookup still degrades only the `pr` leg.
- **The web paces itself against a busy lane and caps its round.** In `tddy-workqueue-web`,
  `useQueryBranch` sends each round through `mapInFlightCapped` with
  `QUERY_BRANCH_MAX_IN_FLIGHT` (4), so a round never has more than four `QueryBranch` calls in
  flight at once. `paceAfterRound` in `queryBranchPacing.ts` keeps a refused or failed branch's
  previous fingerprint, so it never counts as a change; a round with any refusal counts as
  unchanged and advances the `nextQueryBranchDelayMs` backoff.

## Tests

- `tddy-daemon-rpc` `branch_reads` unit tests (3): a refused worktree leg and a refused remote leg
  fail the query `Unavailable`; a timed-out leg degrades alone.
- Bun pacing tests for `queryBranchPacing`: the in-flight cap on a ten-branch round,
  refusal-aware pacing and fingerprint retention (package suite 179/179).
- Cypress `PrStackPollThrottleAcceptance` (3/3) as the regression gate for the poll cadence.

## Follow-ups

The entry in
[docs/dev/todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md](../todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md)
stays open for batching the branches into one call and for pushing branch status through the
status stream. A dated note on that entry records that its "cache the PR status" bullet is
largely answered already by the GitHub inbox.
