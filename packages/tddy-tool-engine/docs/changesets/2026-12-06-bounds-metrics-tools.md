# 2026-12-06 — Metrics tools: definitions, parsing and port (`#bounds` 12/13)

**Type:** Feature

The `tddy-tool-engine` half of the orchestrator metrics tools ([#1144](https://github.com/uppin/tddy-coder/pull/1144)).

- `metrics_tools.rs` — `LIST_METRIC_SERIES`, `QUERY_METRIC`, `METRICS_TOOL_NAMES`, `NO_METRICS`,
  `MAX_POINTS` (1,000), `DEFAULT_LOOKBACK` (24 h), `MetricAggregate` (`avg|min|max|last|rate`),
  `SeriesListing`, `MetricQuery`, the two tool definitions with their JSON schemas,
  `is_metrics_tool`, the `MetricsToolPort` trait with refusing defaults, and
  `execute_metrics_tool(port, home, tool, args, now)` — relative times (`-<n><unit>` for
  `s`/`m`/`h`/`d`) resolved against the explicit `now`, other times RFC 3339, refusals naming the
  bad field, `from > to` refused naming both.
- `project_home_catalogue.rs` — both tools registered for the project-home role, defs appended to
  `project_home_tool_defs_with`; `read_only.rs`'s offered-tool list carries them.

Tests: `tests/metrics_tools.rs` — seven parsing/refusal tests against a recording port double.
`chrono` (already in the tree) entered this crate's dependencies for the RFC 3339 parse.
