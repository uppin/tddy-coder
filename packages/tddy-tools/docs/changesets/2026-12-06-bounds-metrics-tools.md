# 2026-12-06 — Metrics tools: admitted for the project-home role (`#bounds` 12/13)

**Type:** Feature

The `tddy-tools` half of the orchestrator metrics tools ([#1144](https://github.com/uppin/tddy-coder/pull/1144)).

`exec_tool_admission.rs`'s offered-tool list carries `ListMetricSeries` and `QueryMetric` among the
project-home tools a project-home session is advertised, so the MCP `tools/list` shows them and an
ordinary session's list does not.
