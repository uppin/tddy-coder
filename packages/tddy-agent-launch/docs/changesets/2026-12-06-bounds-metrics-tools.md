# 2026-12-06 — Metrics tools: the orchestrator prompt names them (`#bounds` 12/13)

**Type:** Feature

The `tddy-agent-launch` half of the orchestrator metrics tools ([#1144](https://github.com/uppin/tddy-coder/pull/1144)).

The project-home prompt names `ListMetricSeries` and `QueryMetric` beside the automation tools:
which series were recorded in a range, and one series' points over a range aggregated per
`step_secs` (`rate` for counters), for diagnosing resource incidents.
