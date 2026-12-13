# Changeset: Snapshot-mode guidance for skills and commands (#snapshot-only 3/3)

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**PR**: [#1233](https://github.com/uppin/tddy-coder/pull/1233)
**Type**: Feature
**Complexity**: 2 — docs and skill files only, one pin test, no code behaviour change
**Snapshot mode:** full

## Initial Discovery

[2026-12-13-snapshot-only-guidance-initial-discovery.md](./2026-12-13-snapshot-only-guidance-initial-discovery.md)

## Affected Packages

- **agent guidance** (repo root): `.agents/skills/` (plan-streak support, pr-stack, tdd, planning),
  `.agents/commands/` and their `.claude/commands/` mirrors (plan-streak, plan-red, plan-ft-dev,
  green, yolo-streak, validate-changes, pr-wrap, fix-pr). No package code changes.

## Related Feature Documentation

- [2026-12-13-snapshot-only-guidance-prd.md](./2026-12-13-snapshot-only-guidance-prd.md)
- n1: [2026-12-13-snapshot-only-mode.md](./2026-12-13-snapshot-only-mode.md) — consumed, not edited

## Summary

Planners mark frontend-only nodes with `**Snapshot mode:** frontend-only`; implementers switch the
node's worktree with `./snapshot-mode on` and verify before coding; validators state the mode; a
mid-node Rust need stops for an operator decision. Pinned by `scripts/snapshot-guidance.test.ts`.

## Scope

- [ ] Changeset header `**Snapshot mode:** frontend-only|full` + `## Placement` line specified
- [ ] `plan-streak` / `plan-red` / `plan-ft-dev` ask it via the ci-web-only allowlist
- [ ] `green` / `yolo-streak` briefs switch on and verify before coding; on macOS an exit 2 from `./snapshot-mode on` becomes an operator question, `build-local` runs only after approval, and a decline leaves the mode off
- [ ] `validate-changes` / `pr-wrap` state the mode; `fix-pr` keeps it unless Rust is approved
- [ ] Mid-node Rust need: stop, ask, flip off, amend changeset, re-run full
- [ ] Stacked nodes: a frontend-only node on a Rust-changing ancestor is detected (stack base not master, ancestor diff touches Rust); the brief then carries the `build-local` ask (any platform, exit 2, operator-approved only) or reclassifies the node `full`
- [ ] Pin test `scripts/snapshot-guidance.test.ts` green

## Responsibility

This PR owns the guidance text in the skills and commands listed above, the changeset header
contract, and the pin test that keeps every named file carrying its snapshot-mode section.

## Boundaries

It implements no snapshot machinery (n1 owns `./snapshot-mode`, the marker and the error text) and
changes no CI behaviour. It never edits n1's files.

## Placement

**Streak:** `#snapshot-only` — n2 of 3, label 3/3
**Unit:** stack `snapshot-only` — position 2 of 2 (n1 · **n2**)
**Base:** `feature/snapshot-only/mode-core` (n1, #1231)
**Why stacked:** its guidance and tests name n1's published script, marker and error text.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` mode-core | `./snapshot-mode on|off`, `.tddy/snapshot-mode`, the refusal error text | guidance tells planners and implementers to run and quote them | implement or rename any of them |

## Draft PR contract

Publish `scripts/snapshot-guidance.test.ts` failing: it asserts each named skill/command file
carries its snapshot-mode section and that changesets can carry the header. The guidance edits that
make it pass land in the same PR; it never merges in this state.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** no — its tests name n1's published surface, so n1's contract goes first
**Concurrent with:** nothing
**Blocks:** nothing

## Technical Changes

### State A (Current)

No skill or command mentions snapshot mode; a frontend-only node is indistinguishable from a full
node, and nothing tells an implementer to avoid building Rust.

### State B (Target)

Every planning and implementation stage named in Scope carries a snapshot-mode section, the
changeset header exists, and the pin test fails if any named file loses its section.

### Delta

- `.agents/skills/{plan-streak support via planning,pr-stack,tdd}` and
  `.agents/commands/{plan-streak,plan-red,plan-ft-dev,green,yolo-streak,validate-changes,pr-wrap,fix-pr}`
  plus `.claude/commands/` mirrors: one snapshot-mode section each
- `scripts/snapshot-guidance.test.ts` (new): the pin

## Implementation Milestones

- [x] M1: header + Placement contract written into plan-streak/plan-red guidance
- [x] M2: green/yolo-streak switch-on-and-verify brief text
- [x] M3: validate-changes/pr-wrap/fix-pr mode statements and the mid-node Rust stop
- [x] M4: pin test green; mirrors in `.claude/commands/` in step

## Testing Plan

**Primary:** `scripts/snapshot-guidance.test.ts` (`bun:test`) reads each named file and asserts its
section, heading and the exact `./snapshot-mode` verbs. Scoped: `./dev bun test scripts/snapshot-guidance.test.ts`.

## Acceptance Tests

### agent guidance

- [ ] Every named skill/command file contains a `Snapshot mode` section naming `./snapshot-mode on`
- [ ] The planning files specify the `**Snapshot mode:** frontend-only|full` header
- [ ] The green/yolo-streak files specify switch-on, verify, and the mid-node Rust stop-and-ask

## Decisions & Trade-offs

- Q7/Q8 are the operator's (2026-12-13, option A each). The pin test is text-level on purpose: the
  guidance is the deliverable, and a behaviour test would need an agent run, which is n1's e2e scope.

## TODO

- [x] Record initial discovery (`2026-12-13-snapshot-only-guidance-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b — nothing relevant)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved, 19 tests)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./dev bun test scripts/snapshot-guidance.test.ts`) — verify pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (markdown only)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
