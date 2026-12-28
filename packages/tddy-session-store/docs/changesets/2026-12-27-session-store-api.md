# 2026-12-27 — the session store's contract became its own `:api`

**Type:** Refactor

`tddy-session-store`'s interface moved beside the crate: `api/` builds as its own crate
(`tddy_session_store_api`), holding the error types (`BackendError`, `WorkflowError`, `ParseError`),
the session-directory layout (`SESSIONS_SUBDIR`, `slugify_directory_name`, `plan_artifacts_root`,
`default_tddy_data_dir(_for)`) and the session-action value types (`ActionManifest`,
`ActionSummary`, `ActionListResult`, `DiscoveryQuery`, `TestSummary`, `SessionActionsError`,
`classify_session_actions_exit_code`). The implementation depends on it and re-exports it at the
old paths; nothing public moved. (#1459, `#flat-api` 4/9.)

The interface carries no I/O and no engine, so the seven deep modules that used only these values —
`tddy-agent-backend`, `tddy-session-worktree`, `tddy-workflow-engine`, `tddy-zed-extensions`,
`tddy-changeset`, `tddy-presenter`, `tddy-core` — cut their edges onto the implementation and
depend on `api:api` (seven allowlist rows deleted). The session-directory creators moved to
`tddy-changeset::session_dir`, which `tddy-core::output` re-exports at its old path; the crate
dropped its `uuid` dependency with them. `tddy-session-actions` (runs the engine on this crate's
runtime) and `tddy-session-catalog` keep their implementation rows for tranche 3, each behind a
port of its own.
