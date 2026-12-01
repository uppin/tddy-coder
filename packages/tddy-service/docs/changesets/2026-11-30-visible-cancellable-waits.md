# 2026-11-30 — Two project RPCs for the operator's pending waits

**Type:** Feature

`project.ProjectService` gains `ListPendingWaits(project_id)` and
`CancelPendingWait(project_id, wait_id)` — the pending waits of a project's orchestrators on the
daemon serving the call, and the cancel that ends one with cause `cancelled_by_user`, recording
the caller's OS user. `ProjectHandler` (the port) carries both; the `unbundle_service_split`
residual-methods list registers them.
