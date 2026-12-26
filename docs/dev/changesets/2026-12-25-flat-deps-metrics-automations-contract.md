# 2026-12-25 — Modules reach metrics and automations through their APIs

**Type:** Architecture (flat dependencies)
**Branch:** `feature/flat-deps/metrics-automations-contract` (standalone)
**PR:** `#1375` (`#flat-deps` 5/15)
**Snapshot mode:** full

## Summary

Cuts six deep → deep edges of the flat-dependency allowlist without changing behaviour. `tddy-metrics-store`,
`tddy-process-capture`, `tddy-daemon-kernel`, `tddy-daemon-livekit` and `tddy-agent-launch` name
`//packages/tddy-metrics/api` in Bazel, and `tddy-tool-engine` names `//packages/tddy-automations/api`. Their
`Cargo.toml` dependencies are unchanged; the wiring passes the implementations in.

## Technical changes

- **`tddy-metrics/api`**: the `MetricsRecorder` port (the counters and `samples()`, implemented by `DaemonMetrics`), the
  `ProcessReader` port (`walk`, `snapshot`, implemented by `OsProcesses`), and the values they take and answer.
  `ProcessTree::walk` is now `tddy_metrics::process_tree::walk`.
- **Signatures**: `capture_process` takes a `&dyn ProcessReader`; `OsCapturer` and `LaunchSessions` carry one;
  `ProcessSource` and `SessionProcessSource` are built over one; `daemon_store` takes a `SampledSources` value.
- **`tddy-automations/api`**: `model`, `limits` and the trigger and action summaries, re-exported at their old paths.
- **Tests that need the real `tddy-metrics`** moved, with their assertions, to the tests-only parts
  `tddy-metrics-store/whole` and `tddy-process-capture/whole`, and the Bazel acceptance lists name the new labels.
  `tddy-daemon-livekit`'s open-rooms unit test uses a recording fake of the port.
- **Rows deleted:** `P363`, `P420`, `P454`, `P459`, `P486`, `P591`, from `tools/flat-dependencies/allowlist.json` and
  `MAY_STAY`.

## Numbers

| Metric | Before | After |
| --- | --- | --- |
| `P` rows | 586 | 580 |
| `T` rows | 68 | 68 |

## Left open

`P529` and `P281` (`tddy-session-lifecycle`) and `P124` (`tddy-daemon-rpc`) still name the implementations; they wait
for `#1343` and `#1345`. `tddy-agent-launch/src/svc_signal_delete_session.rs`, already over the file-length budget, grew
by two lines; its
[code-issue record](../../../packages/tddy-agent-launch/docs/code-issues/oversized-file-svc-signal-delete-session.md)
carries the measurement.
