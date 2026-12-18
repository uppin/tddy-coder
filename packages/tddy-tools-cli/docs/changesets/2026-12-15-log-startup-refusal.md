# 2026-12-15 — Startup refusal reasons logged to TDDY_TOOLS_LOG_FILE

**Type:** Enhancement

`#session-isolation` 3/5 ([#1245](https://github.com/uppin/tddy-coder/pull/1245)).

- `src/main.rs`: `init_logging()` returns `LogDestination` (`File` when `TDDY_TOOLS_LOG_FILE` opened,
  `Stderr` otherwise); new `report_startup_refusal` helper logs `log::error!(target:
  "tddy_tools::startup", "{message}")` when the log file is active and prints the message once to
  stderr. All startup refusal exits route through it — clap `use_stderr` parse errors, unreadable
  session pointer, Tokio runtime build errors, `run(args)` errors, missing subcommand — with
  unchanged exit codes (`1` / `2`; `--help` / `--version` still exit 0 without logging).
- Tests: added `tests/startup_refusal_logging.rs` (dead-owner pointer refusal in log file and
  stderr, malformed `TDDY_SUBAGENTS_JSON` in log file, missing subcommand and invalid flag logged
  with exit 2 while `--help` logs no `ERROR`, single stderr line when no log file is set).
- Docs: [README.md](../../README.md).
- Validation: `./test -p tddy-tools-cli` 50/50 targets ok; `cargo fmt` clean; `cargo clippy -p
  tddy-tools-cli --all-targets -- -D warnings` reports only the pre-existing `master` lint in
  `tddy-session-activity/src/session_deletion.rs:10` (untouched by this PR). `main.rs` is 446
  production lines (file-length gate passes); clean-code score A.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-15-log-startup-refusal.md).
