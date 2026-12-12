# 2026-12-12 — Orchestrator default `session_type` and `project_storage` split

**Type:** Feature

Added `session_type: Option<String>` to `project_storage::OrchestratorDefaults` and included `session_type.is_some()` in `set_project_orchestrator_defaults`. Decomposed `src/project_storage.rs` (746 → 452 production lines) into `src/project_storage/git_refs.rs` (126 production lines) and `src/project_storage/lifecycle.rs` (185 production lines) with `pub use` re-exports. See [project-service.md](../project-service.md#orchestrator-defaults) and [docs/dev/changesets/2026-12-12-orchestrator-default-session-type.md](../../../docs/dev/changesets/2026-12-12-orchestrator-default-session-type.md).
