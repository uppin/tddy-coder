# 2026-12-20 — the one-call gate reads the host-level launch script store

**Type:** Bug Fix

- `src/launch_manifest.rs`: `gate_for_launch`, `cached_script_for_launch` and
  `worktree_scripts_for_launch` take `tddy_host_roster::LaunchScriptStore` and the tddy home rather
  than the starting session's roster dir, so a script any session installed serves every start on the
  host. They return `Result`: a store that cannot be read fails the start or resume. `gate_for_launch`
  logs the decision at INFO (`session <id>: target launch on host <host>: …`). With
  `legacy_connect` set, the store is not read. `tddy_home_of_session_dir` derives the tddy home from
  `<tddy home>/sessions/<id>`.
- `src/opencode_cli_spawn.rs`, `src/opencode_cli_spawn/resume.rs`: compute the gate and the
  worktree scripts before building the harness launch. A store error answers
  `FAILED_PRECONDITION` naming the session.
- Six already over-budget files grew (largest: `launch_manifest.rs` 635 → 677); the operator deferred
  the splits — `docs/dev/todo/2026-12-20-oversized-files-grown-by-host-launch-store.md`.
