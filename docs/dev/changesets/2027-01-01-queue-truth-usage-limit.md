# 2027-01-01 — A session stopped by a usage limit is detected from Claude's StopFailure hook and marked on its item

**Type:** Feature

`#queue-truth` 8/12. `tddy-session-activity-rules`'s `usage_limit` (`classify_stop`, `classify_failure`,
`resets_at_in`, `resets_at_unix_ms`) and the status `SessionActivityStatus::UsageLimited`; `tddy-agent-backend`'s
Claude hooks install `StopFailure`; the shared hook mapping in `tddy-session-activity/api/hook_request.rs` reports a
usage-limited `StopFailure` as that status (`usage_limit_reset`, `usage_limit_notification_text`) and the
`ReportSessionStatus` handler's notification carries the reset time; `tddy-session-lifecycle`'s `lifecycle_of` reads
the status as `SessionLifecycle::UsageLimited { resets_at, resets_at_unix_ms }`; `tddy-work-queue-rules`'s
`lifecycle_signals` writes `session.lifecycle` and `usage_limit.resets_at` through both recorders;
`tddy-session-agents` maps the status in its two exhaustive matches. Documented in
[pr-stacking.md](../../ft/coder/pr-stacking.md#a-session-stopped-by-a-usage-limit-added-2027-01-02-queue-truth-812),
[session-notifications.md](../../../packages/tddy-session-activity/docs/session-notifications.md) and
[architecture.md](../../../packages/tddy-work-queue/docs/architecture.md).

Decisions kept: the detection source is the `StopFailure` hook (alternatives: text-matching the transcript or the
final message, or an account-usage endpoint tddy holds no credentials for); the reset instant is a structured item
signal, worked out from the agent's own time on the session host's clock, and absent when that time is missing or
names a zone — never guessed; the reset time rides in the status notification's text, because a field on
`SessionNotification` would touch 66 struct literals in 54 files; the idle crossing of the status is not recorded as a
lifecycle, so it cannot overwrite the limit; every other `StopFailure` reports nothing. The classifier's fixtures
follow the field names and phrases of the installed CLI (2.1.352) and are marked FIXME until a real usage-limited
payload is recorded. Deferred: [other agents, and a target's own zone](../todo/2027-01-02-usage-limit-detection-for-codex-cursor-muse-and-target-zones.md).
