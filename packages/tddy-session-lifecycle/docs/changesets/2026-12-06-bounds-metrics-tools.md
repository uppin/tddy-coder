# 2026-12-06 — Metrics tools: the session host carries the store (`#bounds` 12/13)

**Type:** Feature

The `tddy-session-lifecycle` half of the orchestrator metrics tools ([#1144](https://github.com/uppin/tddy-coder/pull/1144)).

`DaemonSessionHost` carries the host's recorded-metrics store (`svc_metrics_store_wiring.rs`):
`with_metrics_store` installs it (builder pattern, `None` until the composition root does),
`metrics_store()` reads it, and the exec-tool handler pulls it from there. The store itself is
opened by the daemon (n7) — the host only holds the `Arc`.
