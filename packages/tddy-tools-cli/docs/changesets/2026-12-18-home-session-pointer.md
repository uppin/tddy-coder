# 2026-12-18 — CLI tests use --session-file and the per-session PATH wrapper

**Type:** Architecture Change

`#session-isolation` 4/5 ([#1246](https://github.com/uppin/tddy-coder/pull/1246)).

- `main.rs`: session-file plumbing follows the new resolution order (no upward walk).
- New `tests/home_session_pointer.rs`: `per_session_wrapper_on_path_reaches_the_session_from_any_cwd_with_no_tddy_env` and `tddy_tools_ignores_a_session_pointer_planted_in_the_working_directory_or_parent_repo`; existing `session_pointer_submit`, `notify_cli_acceptance`, `cli_integration`, `rename_session_cli_acceptance`, and `branch_review_persist_red` suites use `--session-file` and the wrapper.
- Tests: `tests/home_session_pointer.rs`, `tests/session_pointer_submit.rs`, `tests/cli_integration.rs`, `tests/notify_cli_acceptance.rs`.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-18-home-session-pointer.md).
