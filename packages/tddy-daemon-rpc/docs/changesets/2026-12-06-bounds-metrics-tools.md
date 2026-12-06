# 2026-12-06 — Metrics tools: the daemon's answers (`#bounds` 12/13)

**Type:** Feature

The `tddy-daemon-rpc` half of the orchestrator metrics tools ([#1144](https://github.com/uppin/tddy-coder/pull/1144)).

- **Port** (`exec_tool/project_home/metrics.rs`) — `DaemonProjectHome` implements
  `MetricsToolPort` over the host's `MetricsStore`: `list_metric_series` filters by prefix and
  sorts by name then labels, `query_metric` judges a series' existence in the asked range (an empty
  answer and an unrecorded series are both "not recorded in that range") and maps
  `StoreError::NotACounter` through. Store calls run on `tokio::task::spawn_blocking`; a host
  without a store answers `NO_METRICS`. Times are formatted RFC 3339 UTC in answers.
- **Dispatch** (`exec_tool/project_home.rs`) — the two names route to
  `execute_metrics_tool` with `SystemTime::now()`; `DaemonProjectHome` carries the
  `metrics_store` the session host hands it, its dead-code expectation removed.
- **Host plumbing** (`exec_tool.rs`) — `ProjectHomeHost` carries the store from
  `DaemonSessionHost::metrics_store()`.

Tests: `tests/project_home_metrics_tools_acceptance.rs` — seven acceptance tests over a real temp
store through `ExecuteTool` as an orchestrator caller (listing, stepped query, rate, rate on a gauge
refused, unknown series, 1,000-point cap, ordinary-session refusal), with `a_host_recording_metrics`
in the test support.
`exec_tool_admission`'s offered-tool list (in `tddy-tools`) and
`project_home_session_tools_acceptance.rs`'s list carry the two names.
