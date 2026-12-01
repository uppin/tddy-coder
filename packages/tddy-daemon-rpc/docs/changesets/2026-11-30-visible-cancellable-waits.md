# 2026-11-30 — The held stream call registers its wait and answers its end

**Type:** Feature

`hold_and_take` (`exec_tool/project_home_watch_stream.rs`) registers the call's wait on its first
take (deadline = the call's `timeout_ms`), selects on the wait's stop while holding, and adds
`wait_id`, `other_wait_ids`, `replaced` and `stopped` to every answer. A window that passes with
nothing to hand answers `stopped` with cause `timed_out` beside the (possibly empty) batch; a
cancelled, agent-stopped or replaced wait answers `stopped` at once with its cause — the
`StreamRefusal::Replaced` case included, so takeover is a notice, never a refusal. The port also
serves `list_waits` and `stop_wait` for the two new tools, and a non-orchestrator session's inbox
watch flows through the same path, so its stream is a wait too.

The operator's surface: `project.ProjectService.ListPendingWaits` and `CancelPendingWait` —
project-scoped, local to the daemon holding the watching orchestrator, resolved to the caller's OS
user from the session token — implemented in `project/pending_waits.rs` over the host's
`SessionWatchStore`, and registered in the `unbundle_service_split` residual list.
