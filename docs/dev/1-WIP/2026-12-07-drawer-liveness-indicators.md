# Changeset: the drawer draws live, broken-connection and was-live sessions apart

**Date**: 2026-12-07
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 2 — one package (`tddy-session-web`), a handful of owned symbols, unit and component tests
**Base**: `feature/live-truth/liveness-states` (n3, #1182)
**PR**: [#1183](https://github.com/uppin/tddy-coder/pull/1183)

## Initial Discovery

[2026-12-07-drawer-liveness-indicators-initial-discovery.md](./2026-12-07-drawer-liveness-indicators-initial-discovery.md)

## Prerequisites

| Record | Verdict |
|---|---|
| `packages/tddy-session-web/docs/code-issues/oversized-file-sessions-drawer-screen.md` (572) | **Unrelated.** The indicator, grouping and connection-status files are separate. This node does not edit `SessionsDrawerScreen.tsx`. |

## Affected Packages

- `tddy-session-web`: `lib/sessionIndicator.ts`, `SessionIndicatorDot.tsx`, `utils/connectionStatusForSession.ts`, `utils/sessionStackGroups.ts`, `useSessionsDrawerSessionList.ts`, `ProjectHomeEntry.tsx`.

## Related Feature Documentation

- [PRD-2026-12-07-drawer-liveness-indicators.md](../../ft/web/1-WIP/PRD-2026-12-07-drawer-liveness-indicators.md)

## Summary

The dot follows `SessionEntry.liveness`:
- **live** is a solid green dot, as today;
- **unreachable** is a broken-connection icon;
- **was-live** is a hollow green ring;
- **stopped** is grey.

All three non-stopped states sit in the Active group. An `UNSPECIFIED` listing (an older peer) is read from `isActive`, as consented on 2026-12-07.

## Responsibility

- `SessionIndicator` gains `"unreachable"` and `"was-live"`. `sessionIndicatorFor` takes `liveness`.
- `SessionIndicatorDot` draws both states, in the dot shape and the house shape.
- `connectionStatusForSession` distinguishes the states, and the Active/Remaining partition puts the three non-stopped states in Active.
- The orchestrator painting rule (`useSessionsDrawerSessionList.ts:85-92`) counts `LIVE` children only.
- `livenessOf(session)` (`utils/sessionLiveness.ts`) maps `UNSPECIFIED` from `isActive`, marked `TODO(remove once every daemon sends liveness)`.
- `ConnectionStatus` gains `"unreachable"` and `"was-live"`, plus the helper `isLiveStatus(status)`.
  - `sessionBaseView.ts`'s `isDormant` must read `!isLiveStatus(…)`, so a was-live or unreachable session still gets the dormant pane and Resume.
  - The guard test pins that.

## Boundaries

This node does **not**:
- start anything on selection (n5);
- change the dormant pane or the toast;
- change any daemon or proto code (n3 owns the field).

## Placement

**Streak:** `#live-truth`, n4 of 5.
**Unit:** stack `agent-run-record`, position 4 of 5 (n1 · n2 · n3 · **n4** · n5).
**Base:** `feature/live-truth/liveness-states` (n3).
**Why stacked:** it compiles against n3's generated `SessionLiveness` and `SessionEntry.liveness`.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n3 liveness-states (#1182) | `SessionLiveness` + `SessionEntry.liveness` (generated TS) | reads `liveness` to pick the indicator and group | change the proto or the daemon derivation |

## Draft PR contract

The first push is the new `SessionIndicator` members and `livenessOf`, declared with `// TODO(drawer-liveness): implement` bodies, plus the failing tests below.

## Green wave

**Wave:** 2 of 3 (lifted from 1; it needs only n3's **surface**, but sits above n3).
**Greenable independently:** yes, once n3's proto is published. Its tests build `SessionEntry` fixtures with `liveness`.
**Concurrent with:** n3.
**Blocks:** n5, whose selection reads this node's connection status.

## Scope

- [x] Indicator states and their drawing, dot and house.
- [x] Active group holds live, unreachable and was-live.
- [x] Orchestrator painting counts `LIVE` only.
- [x] `UNSPECIFIED` read from `isActive` (consented compat).

## Technical Changes

### State A

- `sessionIndicator.ts:69`: `!isActive` → `"disconnected"`.
- `SessionIndicatorDot.tsx:30-35`: four colours, with no hollow or broken shape.
- `sessionStackGroups.ts:54-61` partitions the sessions by `connectionStatusForSession`, which is `isActive` only.

### State B

Each row's indicator and group follow `liveness`. A `LIVE` row looks as it does today.

### Delta

Per the Responsibility section.

## Implementation Milestones

- [x] `sessionIndicatorFor` returns the right indicator for each state.
- [x] The dot and the house draw the hollow ring and the broken icon, each with its tooltip.
- [x] The partition puts was-live and unreachable rows in Active.
- [x] An orchestrator with only a `WAS_LIVE` child is not painted active.

## Testing Plan

- `bun test` for `sessionIndicator.test.ts` and `sessionStackGroups.test.ts`.
- One Cypress component spec for the drawer's rendering (`mountWithRpc` + `anInMemoryRpcBackend`, listing fixtures carrying each `liveness`).

## Acceptance Tests

| Test | File |
|---|---|
| `each liveness state draws its own indicator in the drawer` | `packages/tddy-session-web/cypress/component/SessionDrawerLivenessIndicators.cy.tsx` |
| `unreachable and was-live sessions sit in the Active group, stopped ones in Remaining` | same |
| `the project main entry's house follows the main's liveness` | same |
| `an orchestrator whose only session is was-live is not painted live` | same |

Unit tests:

| Test | File |
|---|---|
| `sessionIndicatorFor` maps each `liveness`, and `UNSPECIFIED` from `isActive` | `packages/tddy-session-web/src/lib/sessionIndicator.test.ts` |
| a was-live or unreachable session keeps the dormant pane and Resume (guard) | `packages/tddy-session-web/src/sessionBaseView.test.ts` |
| the partition by `liveness` | `packages/tddy-session-web/src/utils/sessionStackGroups.test.ts` |

## Technical Debt & Production Readiness

- **Acceptance-test review:** the operator waived it for nodes 3–5 (2026-12-08).

## Red state (contract commit)

| Test | Fails with |
|---|---|
| `SessionDrawerLivenessIndicators.cy.tsx` (3 of 4) | no `unreachable` or `was-live` `data-status`; was-live and unreachable rows fold under More (the orchestrator guard passes) |
| `sessionIndicator.test.ts` (2 of 4 new) | `"disconnected"` where `"unreachable"` or `"was-live"` was wanted (the stopped and `UNSPECIFIED` guards pass) |
| `sessionStackGroups.test.ts` (1) | was-live and unreachable rows land in the remaining partition |
| `sessionBaseView.test.ts` guard | passes, and must keep passing through green |

- `TODO(remove once every daemon sends liveness)` on `livenessOf`'s `UNSPECIFIED` mapping (consented compat).

## Decisions & Trade-offs

- **Hollow green ring for was-live** (operator, 2026-12-07). Solid green stays strictly "running now".
- **The broken-connection rows sit next to the active ones** (operator, 2026-12-07).

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

Run 2026-12-09, scoped to `tddy-session-web` (the only touched package):

| Gate | Result |
|---|---|
| Scoped unit tests (`bun test` on the 4 touched suites) | 58 pass, 0 fail (was 50 pass / 3 fail red) |
| Full package unit suite (regression sweep) | 427 pass, 0 fail across 49 files |
| Cypress component spec `SessionDrawerLivenessIndicators.cy.tsx` | 4 pass (Xvfb, scoped run) |
| `bun run typecheck` | identical error set to the base commit — pre-existing, all in untouched `cypress/support/rpc/*` fixtures |
| Stub sweep `TODO(\|unimplemented!` in `src/` | only the consented compat marker (`sessionLiveness.ts:23`) and pre-existing unrelated TODOs |

Boundary checks: `## Responsibility` fully delivered (no stub bodies); nothing from `## Dependencies` implemented here (n3's generated `SessionLiveness`/`SessionEntry.liveness` only consumed); `## Boundaries` held (no selection code, no dormant-pane/toast change beyond the `isDormant` predicate this PR owns, no daemon/proto code); no dependent's (n5) behaviour.
## TODO

- [x] Record initial discovery (`2026-12-07-drawer-liveness-indicators-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [x] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
