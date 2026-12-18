# 2026-12-15 — Startup refusal reasons logged to TDDY_TOOLS_LOG_FILE

**Type:** Enhancement

`#session-isolation` 3/5 ([#1245](https://github.com/uppin/tddy-coder/pull/1245)).

Every `tddy-tools` startup refusal now records its exact reason in `TDDY_TOOLS_LOG_FILE`
(`tddy_tools::startup` log target) before exiting, while stderr carries the message exactly once.

- **`tddy-tools-cli`**: `LogDestination` / `report_startup_refusal` helper in `src/main.rs` with all
  refusal exits routed through it, plus binary acceptance suite
  `tests/startup_refusal_logging.rs` ([entry](../../../packages/tddy-tools-cli/docs/changesets/2026-12-15-log-startup-refusal.md)).
- Product changelog: [docs/ft/daemon/changelog/2026-12-15-log-startup-refusal.md](../../ft/daemon/changelog/2026-12-15-log-startup-refusal.md).
