# 2026-12-06 — Orchestrators list and query the daemon's recorded metrics (`#bounds` 12/13)

**Type:** Feature

Two read-only exec tools, `ListMetricSeries` and `QueryMetric`, answer an orchestrator
(project-home) session from the daemon's `MetricsStore` (n7, #1139) — no new RPC. The tool
definitions, their JSON schemas, the argument parsing (RFC 3339 or relative times, labels, step,
aggregate) and the refusals live in `tddy-tool-engine::metrics_tools` (`MetricsToolPort` with
refusing defaults, `execute_metrics_tool` taking `now` explicitly); `tddy-daemon-rpc` implements the
port over the store (`exec_tool/project_home/metrics.rs`, calls on `spawn_blocking`, answers capped
at 1,000 points, series refusal judged in the asked range) and dispatches the two names;
`tddy-session-lifecycle`'s `DaemonSessionHost` carries the store (`with_metrics_store` /
`metrics_store`); `tddy-daemon` opens the store once at mount time before the session host is built
so the host and the runtime share one `Arc` and one sampler, handing it to the host through the new
`BuildContext::open_metrics_store` (a daemon that never mounts attempts it in `into_runtime`) and
filling the sampler's task-count closure's host slot at install time. The catalogue registers both
tools for the project-home role only, the three offered-tool lists carry them, and the orchestrator
prompt names them beside the automation tools.

Tests: `tddy-tool-engine/tests/metrics_tools.rs` (7 parsing/refusal tests against a recording
port double) and `tddy-daemon-rpc/tests/project_home_metrics_tools_acceptance.rs` (7 acceptance
tests over a real temp store: listing, stepped query, rate, rate on a gauge refused, unknown
series, 1,000-point cap, role refusal). The offered-tool list tests in `read_only.rs`,
`exec_tool_admission.rs` and `project_home_session_tools_acceptance.rs` carry the two new names.

Deferred at wrap, recorded in the packages' `code-issues/` (operator, 2026-12-05 — no restructure in
a `#bounds` node): `exec_tool/project_home.rs` 501 → 515 production lines (`oversized-file-project-home.md`,
deferred to the #bounds sweep node). `runtime/mount_host.rs`'s file-length record — created by
#1127's wrap at 500 lines — did not survive its own deferral: #1155's worktree-observer move
brought the file to 489 on `master`, this PR's 3 lines take it to 492, under budget, so the record
was deleted with those final numbers; `svc_host_builders.rs`'s `DaemonSessionHost::new` grew by one
field line (107 → 108 by brace matching, record updated).

Streak: `#bounds` n12 of 13 — #1131, #1135–#1143, this PR, #1145 (n2 livekit-upgrade dropped).
