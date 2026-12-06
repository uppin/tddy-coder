# 2026-12-06 — Metrics tools: the daemon opens the store before the host is built (`#bounds` 12/13)

**Type:** Feature

The `tddy-daemon` half of the orchestrator metrics tools ([#1144](https://github.com/uppin/tddy-coder/pull/1144)).

The resource-history store is opened once per runtime, at mount time (`BuildContext::open_metrics_store`),
before the session host is built, so the host (for the orchestrator metrics tools) and the runtime
share the one `Arc` and its one sampler — a second open would start a second sampler over the same
day files. `into_runtime` attempts the open for a daemon that mounted nothing (no authentication)
and never retries a failed one. The sampler's task-count closure reads the session host through a
`OnceLock` slot that `install_session_host` fills at install time — the store is opened before the
host exists, but the closure only runs on sampler ticks. The host receives the store through
`with_metrics_store` at mount.
