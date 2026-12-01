# 2026-11-30 — Watches and waits follow any session activity

**Type:** Feature

A watch could match only the operator-facing kinds; the session's activity stream — every tool call
with its input and result — was invisible to one. Following a child meant polling
`ReadSessionActivity` or reading its screen. And the cross-host relay's failures were silent: when
udoo's turn events never arrived on 2026-11-30, nothing anywhere said so.

Now a watch can ask for the kind `activity`:

- **One event per tool call, when it ends** (`completed` or `error`) — no `started` event. The
  event carries an `ActivityItemNotice`: `call_id`, `tool_name`, `status`, `input` (a shell call's
  command, otherwise its JSON), `output` (the result or the error message), `truncated` and
  `changed_paths`. Input and output are each cut at 4 KiB (`ACTIVITY_TEXT_MAX_BYTES`) on a character
  boundary; the whole call stays readable through `ReadSessionTranscript` by its `call_id`. The
  notice types live beside `AgentActivityRecord` in `tddy-changeset::agent_activity` — the
  session-notification kernel carries one — and are re-exported under the contract's path,
  `session_watches::activity`.
- **Filters.** `ActivityFilter { tool_names, statuses, text, paths }` narrows at watch creation
  (`CreateSessionWatch.activity`) and a single wait further (`WaitSessionWatchEvents.activity`,
  intersected with the watch's). `text` is a regular expression matched, per line, over the input
  and the output — `^REPORT:` catches a child that reports its result on stdout — and a `text` that
  does not compile refuses the watch and the wait. `statuses` are `completed` and `error` only:
  a call that has not ended publishes nothing.
- **On demand.** A call's end is recorded in the project log only while some watch — local, or a
  remote follow interest — asks for `activity` on that session, so an unwatched session's calls
  evict nothing from any window. The askers are combined behind a `WantsSessionActivity` port the
  activity service is built with; the hook path publishes at `PostToolUse`, and the transcript path
  publishes the calls no hook reported (its branch alone, so one call is still one event). Tool-call
  notifications remain invisible to operator reads (`visible_to` excludes the source).
- **Cross-host.** Activity records travel the existing relay; the follow registration carries
  `wants_activity`, and `FollowRequest` alone drops `deny_unknown_fields` so a follower built before
  the field still registers its follow (the record JSON's `activity` field is dropped by older
  receivers, which `RecordDto` already tolerates). Waits batch with the existing `max_events` and
  `settle_ms`; evictions count in the existing `lost`.
- **Host failures are reported, never silent.** A destination off the roster of live hosts for more
  than 30 s (`HOST_UNREACHABLE_SETTLE`), and one that answers the relay call with an unknown
  internal tool name (a daemon built before the relay existed — reported once per episode, with
  what it answered), is recorded as a record no reader lists and no watch delivers, counted in every
  watch of the project as `lost` — exactly the relay-gap pattern. A send that succeeds clears the
  host's episode. No daemon advertises a version over the peer path, so the cannot-relay report
  quotes the answer rather than a version number.
- **Guidance.** The orchestrator role prompt names `activity` and its four filters, with the
  example: wait on `text: "^REPORT:"` for a child that cannot message.

Operator decisions of 2026-12-01, applied: the `regex` crate was approved; records are written on
demand; one event per call at its end, no start event.

Deferred: a remote `started_by_me` watch (no named follow) records no activity events — the
on-demand check sees no local watch and no follow interest on the session's host; a follow carrying
`wants_activity` covers the named-session case.
