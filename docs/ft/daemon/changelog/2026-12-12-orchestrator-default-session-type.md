# 2026-12-12 — Orchestrator default session_type per project and host

`OrchestratorDefaults` now persists an optional `session_type` field per project and host (`SetProjectOrchestratorDefaults` / `ProjectEntry.orchestrator_defaults`), preserving backwards compatibility with legacy rows where `session_type` is absent. See [Project concept § Data model](../project-concept.md#data-model).
