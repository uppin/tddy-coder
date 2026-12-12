# Changeset: Selectable Project-Home Orchestrator Agent in Project Defaults (`n2`)

**Date**: 2026-12-11
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 3/5 — additive proto field, storage + daemon RPC round-trip, and web defaults/modal wiring with unit, RPC, and Cypress component tests

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-11-agy-orchestrator-project-main-agent-picker-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Add `session_type` to `OrchestratorDefaults` across proto, project storage, daemon RPC, Project Settings, and `NewSessionModal` so operators can choose a default `project_home_main` orchestrator agent per project and host.

## Boundaries

- Does **not** alter `antigravity.yaml` or add `project_home_main` to any agent spec (`n4`).
- Does **not** touch `ProjectHomeSetupPane` (already supports selecting any `project_home_main` agent via `CreateSessionPane`).

## Placement

**Streak:** `#agy-orchestrator` — `n2` of 4
**PR:** #1214 (https://github.com/uppin/tddy-coder/pull/1214)
**Unit:** standalone
**Base:** `master`
**Why standalone:** driven solely by served `capabilities.includes("project_home_main")` metadata and `OrchestratorDefaults` proto/UI; depends on no node of the `hooks-and-activity` stack and nothing in the stack depends on it.

## Dependencies

None (standalone on `master`).

## Draft PR contract

What Pass 2 lands in commit 2 (owned surface + failing tests) before `/green`:
- Owned API surface: `string session_type = 4;` in `packages/tddy-service/proto/project.proto` + regenerated TS bindings, `session_type: Option<String>` on `tddy_projects::project_storage::OrchestratorDefaults`, and `sessionType: string` on `OrchestratorDefaultsChoice` in `packages/tddy-session-create-web/src/orchestratorDefaults.ts`.
- Failing tests pinning: `tddy-projects` YAML round-trip with `session_type`, `tddy-daemon-rpc` `SetProjectOrchestratorDefaults` / `ListProjects` round-trip, `orchestratorDefaults.test.ts` mapping, and `ProjectSettingsPane.cy.tsx` multi-agent picker behavior.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — all Rust and web tests mount or call this node's own proto/RPC/UI components with fixtures serving multiple `project_home_main` agents.
**Concurrent with:** `n1` (`feature/agy-orchestrator/hooks-and-activity`)
**Blocks:** none

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n3 ⇒ n4      (n2: standalone)

## Affected Packages

- **tddy-service**: [README.md](../../packages/tddy-service/README.md) — `OrchestratorDefaults.session_type = 4` in `proto/project.proto`
- **tddy-client-web**: [README.md](../../packages/tddy-client-web/README.md) — regenerated `gen/project_pb.ts`
- **tddy-projects**: [project-service.md](../../packages/tddy-projects/docs/project-service.md) — `OrchestratorDefaults.session_type` persistence
- **tddy-daemon-rpc**: [README.md](../../packages/tddy-daemon-rpc/README.md) — `orchestrator_defaults.rs` and `entries.rs` mapping
- **tddy-session-create-web**: [README.md](../../packages/tddy-session-create-web/docs/README.md) — `orchestratorDefaults.ts`, `ProjectSettingsPane.tsx`, `useNewSessionModalCatalog.ts`

## Related Feature Documentation

- [PRD-2026-12-11-agy-orchestrator-project-main-agent-picker.md](./PRD-2026-12-11-agy-orchestrator-project-main-agent-picker.md)
- [Project Concept](../ft/daemon/project-concept.md)
- [Models and Agents](../ft/web/models-and-agents.md)

## Summary

Persist and expose an optional `session_type` in `OrchestratorDefaults` so Project Settings and `NewSessionModal` support choosing among multiple `project_home_main` agents on a host.

## Background

`ProjectSettingsPane` currently picks the first agent with `project_home_main` (`orchestratorSessionTypeFor`), and `useNewSessionModalCatalog` always initializes the Orchestrator kind to `capableAgents[0]`. With Antigravity gaining `project_home_main` in `n4`, operators need a per-project default agent choice stored alongside `model`, `effort`, and `provider_account_id`.

## Scope

- [ ] **Package Documentation**: Update `project-service.md` and `tddy-session-create-web` docs at wrap
- [x] **Implementation**: Proto field + TS codegen, storage, RPC mapping, ProjectSettingsPane picker, NewSessionModal pre-selection
- [ ] **Testing**: Rust unit/RPC + Vitest + Cypress component tests passing (Rust + Vitest passing locally; Cypress verified via `tsc --noEmit`, executed on CI)
- [ ] **Integration**: `ProjectSettingsPane` -> `SetProjectOrchestratorDefaults` -> `NewSessionModal` data flow verified
- [x] **Code Quality**: Scoped `clippy`, `cargo fmt`, and web typecheck/tests clean

## Technical Changes

### State A (Current)
- `OrchestratorDefaults` in `project.proto`, `tddy-projects`, and `orchestratorDefaults.ts` only has `model`, `effort`, and `provider_account_id`.
- `ProjectSettingsPane.tsx` fixes `selectedAgent` and `sessionType` to the first `project_home_main` agent on `daemonInstanceId`.
- `useNewSessionModalCatalog.ts` defaults `kind === "orchestrator"` to `capableAgents[0]?.sessionType ?? null`.

### State B (Target)
- `OrchestratorDefaults` includes optional `session_type` (`""` / `None` = host default first `project_home_main` agent).
- `ProjectSettingsPane.tsx` shows an Agent selector in "New orchestrators" when `capableAgents.length > 1`, dynamically updating `selectedAgent` / `sessionType` / model / effort / provider fields, and resetting model/effort/provider when switching agents.
- `useNewSessionModalCatalog.ts` initializes `sessionType` for `kind === "orchestrator"` from `savedDefaults.sessionType` when present in `capableAgents`, falling back to `capableAgents[0]` when absent or unavailable.

### Delta (What's Changing)
- **tddy-service / tddy-client-web / tddy-rust-typescript-tests**: Add `string session_type = 4;` to `OrchestratorDefaults` in `proto/project.proto` and regenerate TS files.
- **tddy-projects**: Add `pub session_type: Option<String>` to `OrchestratorDefaults` in `src/project_storage.rs` and include `d.session_type.is_some()` in `set_project_orchestrator_defaults`.
- **tddy-daemon-rpc**: Map `session_type` in `src/project/orchestrator_defaults.rs` and `src/project/entries.rs`.
- **tddy-session-create-web**: Extend `OrchestratorDefaultsChoice`, `orchestratorDefaultsFor`, `orchestratorDefaultsMessage` in `src/orchestratorDefaults.ts`; add agent picker in `src/ProjectSettingsPane.tsx`; honor `savedDefaults.sessionType` in `src/useNewSessionModalCatalog.ts`.

## Implementation Milestones

- [x] Milestone 1: Proto schema + TypeScript bindings regenerated
- [x] Milestone 2: `tddy-projects` & `tddy-daemon-rpc` persistence and RPC round-trip
- [x] Milestone 3: `tddy-session-create-web` defaults helper, `ProjectSettingsPane` picker, and `NewSessionModal` pre-selection

## Testing Plan

### Testing Strategy
- **Unit + RPC Acceptance + Cypress Component**: Verify YAML persistence in `tddy-projects`, gRPC round-trip in `tddy-daemon-rpc`, pure helpers in Vitest, and multi-agent UI interactions in `ProjectSettingsPane.cy.tsx` / `NewSessionModal`.

### Coverage Requirements
- [ ] Happy path: Save `session_type` in `ProjectSettingsPane`, verify `SetProjectOrchestratorDefaultsRequest` carries `sessionType`, and `NewSessionModal` initializes on it
- [ ] Compatibility: Legacy defaults without `session_type` read as empty/`None` and fall back to first `project_home_main` agent
- [ ] Edge cases: Single `project_home_main` agent hides or keeps single default cleanly; changing agent clears stale model/effort/provider

## Acceptance Tests

### tddy-projects & tddy-daemon-rpc
- [x] **Unit/Acceptance**: `orchestrator_defaults_persist_and_round_trip_session_type` (`packages/tddy-projects/tests/project_orchestrator_defaults_storage.rs`, `packages/tddy-daemon-rpc/tests/project_orchestrator_defaults_rpc_acceptance.rs`)

### tddy-session-create-web
- [x] **Unit**: `orchestratorDefaultsFor` and `orchestratorDefaultsMessage` handle `sessionType` (`packages/tddy-session-create-web/src/orchestratorDefaults.test.ts`)
- [ ] **Component**: `ProjectSettingsPane` lets operator pick among multiple `project_home_main` agents and saves `sessionType` (`packages/tddy-session-create-web/cypress/component/ProjectSettingsPane.cy.tsx` — typecheck clean, Cypress run deferred to CI without Xvfb)

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **Keep `orchestratorSessionTypeFor` as fallback**: Leaving `sessionType` empty means "use the host's first `project_home_main` agent", preserving 100% compatibility with existing `projects.yaml` files and tests.

## Refactoring Needed

## Validation Results

## References

- [PRD-2026-12-11-agy-orchestrator-project-main-agent-picker.md](./PRD-2026-12-11-agy-orchestrator-project-main-agent-picker.md)

## TODO

- [x] Record initial discovery (`2026-12-11-agy-orchestrator-project-main-agent-picker-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (`PRD-2026-12-11-agy-orchestrator-project-main-agent-picker.md`)
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [ ] Run the touched packages' tests (`./test -p ...` + web Vitest/Cypress) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Final validation (/validate-changes)
- [x] Linting and formatting (`cargo clippy -p ... -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
