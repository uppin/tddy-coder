# 2026-11-30 — The `activity` watch kind, its filters, and the relay's host reports

**Type:** Feature

- **The kind and its filter** (`session_watches/activity.rs`): `WatchKind::Activity` matches an
  `agent_tool_call` record — one event per tool call, when it ends — narrowed by `ActivityFilter`
  (`tool_names`, `statuses`, `text`, `paths`), whose `text` is a regular expression compiled once
  per filter (`OnceLock` cache; equality ignores the cache, which is `text`'s own compilation) and
  matched per line over the notice's input and output. `ActivityFilter::validated` refuses a
  `text` that does not compile; `from_json` reads a watch tool's `activity` argument, statuses
  included. `WatchFilter` gains `activity: Option<ActivityFilter>` (serde default), applied at the
  match; `StreamPick` gains the same for one wait, intersected with the watch's.
- **On-demand recording.** `SessionWatchStore::has_activity_watch` and `wants_activity` answer
  whether a watch of the project asks for the kind on a session; the session-notification log
  records an `AgentToolCall` notification only when it carries a notice, and no operator read lists
  it (`visible_to` excludes the source). The hook path publishes a call's end at `PostToolUse`
  through the new `WantsSessionActivity` port (`NoSessionActivityInterest` is gone — the port is an
  `Option`), and the transcript path publishes the calls no hook reported.
- **The relay reports its destination failures** (`notification_relay/reports.rs`):
  `RelayPorts::on_roster` says whether a host is live; a destination off it for
  `HOST_UNREACHABLE_SETTLE` (30 s, injectable through `with_unreachable_settle`), and one that
  answers the relay call with an unknown tool name (once per episode, with its answer), is appended
  by `ProjectNotificationLog::append_host_report` as a record no reader lists and no watch delivers,
  counted in every watch's `lost` — the relay-gap pattern. A send that succeeds clears the host's
  episode. `FollowRequest` gains `wants_activity` and drops `deny_unknown_fields` alone, so an
  older follower still registers; `Interest` carries the ask, and `has_activity_interest` answers
  it for the publish site.
- **Restructured by the file gate**: `notification_relay.rs` 913 → 489 production lines — the
  failure reporting to `notification_relay/reports.rs` (109), the pass and its batching to
  `notification_relay/passes.rs` (366); `project_notification_log.rs` 545 → 468 — the record, scope
  and answers to `project_notification_log/record.rs` (90). Mechanical moves, re-exported paths.
