# 2026-12-18 — Global `--session-file` flag and hermetic CLI integration tests

**Type:** Bug Fix

`#session-isolation` 1/5 ([#1242](https://github.com/uppin/tddy-coder/pull/1242)).

- `src/main.rs`: added global `--session-file <PATH>` (`Args.session_file`) and passed it to `tddy_tools::session_source::resolve_current_session_with_file`.
- Tests: added `tests/session_source_env.rs` (real `--mcp` stdio handshake with `TDDY_REMOTE_*` despite dead-owner ancestor pointer, no adoption of live ancestor pointer's `TDDY_REPO_DIR`, and CLI `--session-file` valid/missing paths); updated 14 existing integration test suites to scrub inherited `TDDY_*` env vars (and set a temporary working directory in `git_ssh_cli.rs`) so they stay hermetic when run inside a daemon-launched session.
- Docs: [README.md](../../README.md).

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-env-session-source.md).
