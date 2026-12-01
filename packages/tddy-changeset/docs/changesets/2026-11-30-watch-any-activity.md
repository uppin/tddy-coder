# 2026-11-30 — The activity notice beside the activity log

**Type:** Feature

`agent_activity.rs` gains the notice one ended tool call becomes — `ActivityItemNotice` (call_id,
tool_name, status, input, output, truncated, changed_paths), `ActivityStatus` (`completed`,
`error`; no `running`, per one event per call), `ACTIVITY_TEXT_MAX_BYTES` (4 KiB) and
`ActivityItemNotice::of_record`, which answers `None` for a call that has not ended. A shell
call's input is its `command`; any other tool's is its compact JSON; a string result is verbatim, a
`null` is empty, anything else compact JSON; a failed call's output is its error message; the cut
never splits a character.

Split out again to `activity_notice.rs` (130 production lines) by the file gate of the same
changeset — `agent_activity.rs` stood at 519 against the 500-line budget — and re-exported from
`agent_activity`, so every path that names the notice keeps working.
