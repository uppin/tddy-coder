# 2026-12-27 — tddy-session-store's errors, paths and action values reach their callers through an api

**Type:** Refactor

`tddy-session-store` gained an `:api`, and the seven deep modules that used only three of its
surfaces now depend on that instead of the whole crate — cutting the seven allowlist rows `P416`,
`P546`, `P572`, `P580`, `P432`, `P490` and `P449` (#1459, `#flat-api` 4/9). Behaviour is unchanged;
every existing test keeps its assertions.

- `api/` — the crate's `:api` (crate `tddy_session_store_api`): the error types every layer of the
  workflow reports through (`BackendError`, `WorkflowError`, `ParseError`), the on-disk
  session-directory layout (`SESSIONS_SUBDIR`, `slugify_directory_name`, `plan_artifacts_root`,
  `default_tddy_data_dir(_for)`) and the session-action value types (`ActionManifest`,
  `ActionSummary`, `ActionListResult`, `DiscoveryQuery`, `TestSummary`, `SessionActionsError`) with
  `classify_session_actions_exit_code`, the CLI exit-code mapping that travels with the error. The
  interface holds only value types and path shapes — no I/O, no engine — and depends on nothing but
  `tddy-workflow` and the third-party crates it names. The implementation depends on it and
  re-exports it at the old paths, so `tddy_session_store::error::*`,
  `tddy_session_store::output::SESSIONS_SUBDIR` and friends keep resolving, and through the
  `tddy-core` facade `tddy_core::error` and `tddy_core::output` too.
- The session-directory creators (`create_session_dir_{in,under,with_id}_on`) moved to
  `tddy-changeset` (`session_dir.rs`) — a path join and a `create_dir_all` through the `Fs` port.
  The crates that need only a directory take it from there (or through `tddy_core::output`, which
  re-exports the creators at their old path) without linking the storage crate;
  `tddy_session_store::output::create_session_dir_*` ceased (its only users switched here), and the
  store dropped its `uuid` dependency with them.
- The seven callers switched: `tddy-agent-backend`, `tddy-session-worktree`, `tddy-workflow-engine`,
  `tddy-zed-extensions`, `tddy-changeset`, `tddy-presenter` and `tddy-core` depend on
  `api:api` in Bazel and name the interface's paths; their `Cargo.toml` keep naming
  `tddy-session-store`, whose path dep creates no Bazel edge (the pattern `tddy-credential-sync`'s
  api already uses).
- `tddy-core`'s test data dropped the `tddy-session-store-cargo-files` label — a test-only edge to
  the implementation the deleted row no longer permits; the architecture tests read the manifests
  through the root `workspace-cargo-files` group they already carry.

Kept for tranche 3, each needing a port of its own: `P521` (`tddy-session-catalog`, an
`ActionDiscovery` port) and `P514` (`tddy-session-actions`, a `SessionActionEngine` port); the
session-actions values did not move into `tddy-session-actions`, which would have added an edge to
`tddy-actions`.
