# A busy QueryBranch lane slows the PR-Stack view down instead of keeping it at full rate - PRD

**Date**: 2026-12-04
**PRD Type**: Bug Fix
**Streak**: `#bounds` 5/13 (`feature/bounds/querybranch-pacing`)

## Affected Features

- [docs/ft/web/prstack-package.md](../prstack-package.md) — branch polling cadence
- [docs/ft/coder/pr-stack-live-status.md](../../coder/pr-stack-live-status.md) — QueryBranch answers when the lane is full

## Summary

- **Daemon:** when the QueryBranch lane refuses any leg of a call, the call fails `Unavailable` as a
  whole. Today the worktree and remote legs swallow the refusal and answer "no worktree" / "no remote",
  which the view then shows as fact.
- **Web:** a refused or failed branch query keeps the row's previous resolution and does **not** count
  as a change, so the poll's backoff (5 s → 15/30/60 s) engages; a round that saw any refusal waits at
  least the next backoff step; a round sends at most 4 queries at once (the lane's size).

## Background

6.2k QueryBranch refusals in the 2026-12-04 Desktop log. The view fires one query per branch in
parallel; a refusal returns `null`, which enters the round's fingerprint, so refusals that vary between
rounds reset `unchangedPolls` and a busy stack stays at 5 s. Batching or pushing branch status stays in
`docs/dev/todo/2026-11-28-pr-stack-querybranch-call-volume-follow-ups.md` (operator, 2026-12-04).

## Proposed Changes

### What's Changing

- `tddy-daemon-rpc`: refused legs propagate `Unavailable`.
- `tddy-workqueue-web`: refusal-aware fingerprint and backoff, in-flight cap.

### What's Staying the Same

- Lane size and coalescing, the pacing steps, hidden-page pause, resolution contents.

## Impact Analysis

### Technical Impact

One Rust crate, one web package; no proto change.

### User Impact

A busy stack never shows a fake "no worktree"; rows keep their last known state while the lane is busy.

## Implementation Plan

One PR.

## Acceptance Criteria

- [ ] A QueryBranch whose worktree or remote leg is refused fails `Unavailable` instead of answering an empty leg.
- [ ] A row whose query was refused keeps its previous resolution.
- [ ] Rounds that only differ by refusals count as unchanged, so the cadence steps down to 15 s and beyond.
- [ ] A ten-branch stack never has more than four queries in flight.
- [ ] A query that timed out (rather than being refused) still degrades its leg alone, as today.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-querybranch-pacing.md` (changeset)
