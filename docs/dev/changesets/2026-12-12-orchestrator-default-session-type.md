# 2026-12-12 — Selectable project-home orchestrator agent in project defaults

**Type:** Feature

Added optional `session_type` to `OrchestratorDefaults` across proto, project storage, daemon RPC, Project Settings, and `NewSessionModal`:

- **Proto & bindings (`tddy-service`, `tddy-client-web`, `tddy-rust-typescript-tests`)**: Added `string session_type = 4;` to `OrchestratorDefaults` in `proto/project.proto` and regenerated the TypeScript bindings.
- **Storage & RPC (`tddy-projects`, `tddy-daemon-rpc`)**: Added `pub session_type: Option<String>` to `project_storage::OrchestratorDefaults`, included `session_type.is_some()` in `set_project_orchestrator_defaults` and `project_entry_from`, and mapped `proto.session_type` in `orchestrator_defaults::stored_from`.
- **Web (`tddy-session-create-web`)**: Extended `OrchestratorDefaultsChoice`, `orchestratorDefaultsFor`, and `orchestratorDefaultsMessage` with `sessionType`; added `resolveOrchestratorSessionType` and `capableOrchestratorAgents`; added the Agent selector in `ProjectSettingsPane` when more than one `project_home_main` agent is served (clearing model/effort/provider on agent switch); and pre-selected `savedDefaults.sessionType` in `useNewSessionModalCatalog` when served on the host (ignoring saved model/effort/provider when switching to or falling back to another agent).
- **File-length gate (`pr-wrap` step 3.5)**: Decomposed `packages/tddy-projects/src/project_storage.rs` (746 → 452 production lines) via `tddy-tools restructure` (`move_item`, `reexport: "glob"`), extracting `project_storage/git_refs.rs` (126 production lines) and `project_storage/lifecycle.rs` (185 production lines).
- **Code-issue gate**: Ran `tddy-tools analyze` (`coverage` + `report`) on `tddy-projects` (max CRAP 13.0, 0 new/reopened issues) and inspected touched `tddy-daemon-rpc` handlers (`stored_from`, `project_entry_from`; 0 new/reopened issues).

See [Project concept § Data model](../../ft/daemon/project-concept.md#data-model), [Session drawer § Project settings pane](../../ft/web/session-drawer.md#project-settings-pane), [Create-session package § New session modal](../../ft/web/create-session-package.md#new-session-modal), and [project-service.md](../../../packages/tddy-projects/docs/project-service.md#orchestrator-defaults).
