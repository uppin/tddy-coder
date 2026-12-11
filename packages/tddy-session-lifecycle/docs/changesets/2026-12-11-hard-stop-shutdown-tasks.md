# 2026-12-11 — Shutdown ends every agent through termination tasks and waits for them

**Type:** Fix
**PR:** [#1194](https://github.com/uppin/tddy-coder/pull/1194) (`#hard-stop` 3/5)

`connection_service/svc_shutdown_terminations.rs` (new): `ShutdownCandidate` /
`ShutdownCandidateKind` (`PtyMain`, `TmuxRunMain`, `ProcessTab`, `SandboxRunner`),
the pure selector `sessions_to_terminate_at_shutdown`, `ShutdownTerminations`
(`tasks`, `remaining`, `wait_all` with 5 s progress lines), and
`DaemonSessionHost::begin_shutdown_terminations` — one `terminate_session` task with
`StopCause::Shutdown` per picked session, all graces concurrent, unresolvable
sessions issuing nothing. `svc_shut_down_children.rs` awaits the phase before
`kill_all`. Shutdown-terminated mains record their ends like any per-session stop;
only what `kill_all` still cancels stays `running`.
