# PRD: Snapshot-mode guidance for planning and implementation (#snapshot-only 3/3)

**Date**: 2026-12-13
**Type**: Feature
**Streak:** `#snapshot-only` — n2 of 3, label 3/3

## Summary

The planning skills and commands learn about snapshot mode (n1): a planner can mark a node
frontend-only, an implementer switches its worktree to snapshot mode and verifies with snapshot
binaries, and a node that turns out to need Rust stops and asks instead of silently building.

## Operator decisions (2026-12-13, option A)

- Q7: changesets gain a `**Snapshot mode:** frontend-only|full` header plus a `## Placement` line.
  `plan-streak` and `plan-red` ask the question using the `scripts/ci-web-only.ts` allowlist as the
  test (every planned path a JS workspace package or web CI input means frontend-only is available).
- Q8: `green` and `yolo-streak` briefs run `./snapshot-mode on` and verify (recorded SHA,
  `TDDY_WORKSPACE_BIN_DIR`, one refused Rust build) before coding. `validate-changes` and `pr-wrap`
  state the mode. Mid-node Rust need: stop, ask the operator, flip off, amend the changeset to
  `full`, re-run the full checks. No automatic fallback.

## Acceptance criteria

- [ ] A planned frontend-only node carries `**Snapshot mode:** frontend-only` and a Placement line.
- [ ] A `/green` brief for such a node switches snapshot mode on and verifies it before coding.
- [ ] `validate-changes` and `pr-wrap` output states the node's snapshot mode.
- [ ] A mid-node Rust need stops the node; nothing builds Rust until the operator approves `off`.
