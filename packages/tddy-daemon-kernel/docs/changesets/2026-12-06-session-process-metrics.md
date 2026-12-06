# 2026-12-06 — metrics_store.session_processes

**Type:** Feature

`MetricsStoreConfig.session_processes: bool`, default `true`: whether the resource-history
sampler records every live session's process tree (the `session_*` series). With `false` the
daemon asks the session host for no roots and walks nothing; the daemon's own series are
unaffected. Applies at startup only, like the rest of the section.
See [Resource history](../../../ft/daemon/daemon-settings.md#resource-history-metrics_store).
