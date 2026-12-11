# Selectable Project-Home Orchestrator Agent in Project Defaults (`n2`) — PRD

**Date**: 2026-12-11
**PRD Type**: Enhancement

## Affected Features

- **Primary Feature**: [Project Concept](../ft/daemon/project-concept.md)
- **Related Feature 1**: [Models and Agents](../ft/web/models-and-agents.md)
- **Related Feature 2**: [Create Session Package](../ft/web/create-session-package.md)

## Summary

Add an optional `session_type` field to `OrchestratorDefaults` across `project.proto`, `tddy-projects`, `tddy-daemon-rpc`, and `tddy-session-create-web`, so operators can select which `project_home_main` agent a project's new orchestrator sessions default to in Project Settings and `NewSessionModal`.

## Background

`ProjectHomeSetupPane` (via `CreateSessionPane`) already lets an operator choose any agent declaring `project_home_main` when setting up main, and `NewSessionModal` already lists `project_home_main` agents in its Orchestrator agent dropdown. However, `ProjectSettingsPane`'s "New orchestrators" defaults section picks `capableAgents[0]` unconditionally via `orchestratorSessionTypeFor`, and `OrchestratorDefaults` in `project.proto` only stores `model`, `effort`, and `provider_account_id`. Once more than one `project_home_main` agent exists on a host (e.g., `claude-cli` and `antigravity-cli`), operators need to persist their preferred default orchestrator agent per project/host.

## Proposed Changes

### What's Changing
- Add `string session_type = 4;` to `OrchestratorDefaults` in `packages/tddy-service/proto/project.proto` and regenerate TypeScript bindings (`tddy-client-web`, `tddy-rust-typescript-tests`).
- Persist `session_type: Option<String>` in `tddy_projects::project_storage::OrchestratorDefaults` and map it in `tddy-daemon-rpc` (`orchestrator_defaults.rs` and `entries.rs`).
- Add an **Agent** selector in `ProjectSettingsPane.tsx`'s "New orchestrators" defaults section when ≥2 `project_home_main` agents exist on the host, dynamically driving the Model, Effort, and Provider pickers for that chosen agent (clearing incompatible model/effort/provider choices when switching agent).
- Update `useNewSessionModalCatalog.ts` so `kind === "orchestrator"` initializes `sessionType` from `savedDefaults.sessionType` when that agent is available on the host, falling back to `capableAgents[0]` otherwise.

### What's Staying the Same
- Existing `projects.yaml` rows without `session_type` deserialize identically (`None`) and behave as before.
- Single-`project_home_main`-agent hosts keep the compact UI without showing an unnecessary agent dropdown.

## Impact Analysis

### Technical Impact
- Additive proto field (`string session_type = 4`) is wire-compatible with older clients/daemons.
- Completely independent of `n1`, `n3`, and `n4` — driven solely by served `project_home_main` capability metadata.

### User Impact
- Operators can configure a project's default orchestrator agent (e.g., Antigravity vs. Claude) once in Project Settings and have `+ New session` → Orchestrator pre-select it along with its matching model, effort, and provider defaults.

## Implementation Plan
1. Add `session_type = 4` to `project.proto` and regenerate TypeScript proto definitions.
2. Add `session_type: Option<String>` to `tddy-projects` storage and `tddy-daemon-rpc` handlers/entries.
3. Update `orchestratorDefaults.ts`, `ProjectSettingsPane.tsx`, and `useNewSessionModalCatalog.ts` in `tddy-session-create-web`.
4. Add unit, RPC acceptance, and Cypress component tests.

## Acceptance Criteria
- [ ] `SetProjectOrchestratorDefaults` persists and returns `session_type` per host in `projects.yaml` and `ProjectEntry`.
- [ ] `ProjectSettingsPane` renders an Agent selector for `OrchestratorDefaults` when ≥2 `project_home_main` agents exist and probes models/effort/providers for the chosen agent.
- [ ] `NewSessionModal` pre-selects `savedDefaults.sessionType` for Orchestrator sessions when present and valid on the host.

## References
- [Project Concept](../ft/daemon/project-concept.md)
- [Models and Agents](../ft/web/models-and-agents.md)
