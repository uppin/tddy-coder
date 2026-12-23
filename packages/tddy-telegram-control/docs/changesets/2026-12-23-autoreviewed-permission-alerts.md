# 2026-12-23 — Pending-question alerts are held for a grace period

**Type:** Fix

`TelegramDaemonHooks` no longer sends a pending-question alert the moment it is published. The
alert is held for `PENDING_QUESTION_ALERT_GRACE_PERIOD` (15 s, `telegram_session_subscriber.rs`),
keyed by (session, request): a notification that settles the session's question while held — its
tool running, a new turn, the turn done, the session ended or active again — drops the hold and
no message is sent, because the harness settled its own prompt (Muse's report-only hooks
never carry its Auto-review decision; Claude's orchestrator and terminal answers are likewise
only visible as the session moving on). Still pending when the period ends, the alert is sent
exactly once per request, rendered and routed as before. Tests drive the hold on paused tokio
time (`tokio` `test-util` dev-dependency); see
[the cross-package entry](../../../../docs/dev/changesets/2026-12-23-autoreviewed-permission-alerts.md).
