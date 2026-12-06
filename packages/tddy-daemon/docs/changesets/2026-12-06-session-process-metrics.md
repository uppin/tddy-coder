# 2026-12-06 — The sampler is wired to the live sessions' roots

**Type:** Feature

Wiring only: `open_metrics_store` hands `daemon_store` a `SessionProcessMetrics` chosen by
`metrics_store.session_processes` — `On(session_roots)`, whose closure reads the session host
through the `session_host_slot` (empty until `install_session_host` fills it) and answers
`session_process_roots(tddy_data_dir)` on the runtime's blocking pool, mirroring `task_counts`;
or `Off`. Nothing else changes.
See [Resource history](../../../ft/daemon/daemon-settings.md#resource-history-metrics_store).
