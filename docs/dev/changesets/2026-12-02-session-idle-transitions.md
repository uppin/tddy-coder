# 2026-12-02 — Session idle/active transitions; the project-home idle reaper removed

**Type:** Feature · **PR:** #1096 (`#automations` 1/4)

`tddy_session_activity::idle_transitions` (`ActivityPhase`, `phase_of`, `IdleTransition`, `transition`)
is the single active/idle predicate. `report_session_status` compares the status the session held
before the write with the reported one and publishes the crossing, after the status's own notification,
as `SessionNotificationSource::BecameIdle` / `BecameActive`. `WatchKind::{BecameIdle, BecameActive}` and
`tddy-tool-engine`'s `WATCH_KINDS` carry them end to end (`ALL` and `WATCH_KINDS` have 14 entries
beside the split-repo `codebase_connection`); `tddy-tools monitor --kinds` names them.
`SessionNotificationSource::reaches_the_operator` replaces `is_a_sessions_own` at the drawer relay and
the log's operator read, and is false for the two transitions; Telegram declines them.

The reaper is gone: `tddy-agent-launch`'s `project_home_idle.rs`, the host's
`reap_idle_project_home_sessions`, `tddy-daemon`'s 30 s reaper task and its wiring, and the two
`project_home_idle_*_acceptance` suites in `tddy-session-lifecycle` (deleted with the operator's
approval, 2026-12-02). `ProjectHomeConfig::idle_stop_secs` is `Option<u64>`;
`DaemonConfig::retired_key_warnings()` names it and `runtime::build` logs each warning once.

**Backlog entries closed:** "Project-home auto-stop cannot stop an untracked session process"
(`2026-10-23-project-home-auto-stop-untracked-processes`) — the reaper it describes no longer exists;
the stop an automation performs has `TerminateSession`'s reach (held sessions only).

**Code issues:** `tddy-daemon` `complexity-mount-host-build-session-host` — touched file, unchanged
(74 → 74 by brace matching); record kept.

**Tests:** `idle_transitions_unit`, `idle_transition_events_acceptance`,
`idle_transition_watch_kinds_acceptance` (`tddy-session-activity`), `retired_project_home_key`
(`tddy-daemon-kernel`), `project_home_watch_tools` (`tddy-tool-engine`). The status-report acceptance
helper of `pending_question_capture_acceptance` narrows what it reads off the bus to operator-facing
notifications, since a report may now also publish a transition.
