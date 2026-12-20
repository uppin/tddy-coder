# 2026-12-20 — A session start keeps its progress as its task's tagged log

**Type:** Feature · **PR:** [#1268](https://github.com/uppin/tddy-coder/pull/1268) (`#start-tab` 1/8, stack root)

Every streamed session start (`StreamStartSession`, the `start_session` task) writes what it does
into its task's line log: one human-readable line per forwarded event, each carrying a structured
tag, ending with a `start.end` line. The task is spawned with a line log, `Retention::Kept` and
labels naming its owner (`os_user`), project, session type and agent, plus `display_name`,
`target` and `orchestrator_session_id` when the request names them. A succeeded start's task
result is `{"session_id": "<id>"}`; a start refused for a taken branch ends its task failed,
naming the branch, its owner and the suggested branch.

`tddy-task` carries the tag: `LogTag { kind, attributes }`, `LogLine.tag`,
`TaskLog::append_tagged`; a tagged line's `log.jsonl` entry carries
`"tag":{"kind":…,"attributes":{…}}`, an untagged line writes no `tag` field, and a log written
before tags existed still reads. `tasks.proto` carries `TaskLogTag` and `TaskLogLine.tag = 5`;
`tddy-daemon-sandbox::task_view::log_line_to_proto` maps it, so `ReadTaskOutput`, `GrepTaskOutput`
and `WatchTask` answer the tag; the generated TypeScript is regenerated. The tag vocabulary and
the event-to-line rendering live in `tddy-agent-launch::start_task_log` (`StartLogRenderer`,
`start_end_line`); `start_task_spec` in `start_task.rs` builds the kept, labelled spec the spawn in
`session_coordinate_handlers.rs` uses. Clone progress is logged on a stage change or every
5 %; keep-alives and attachment progress write no line.

Acceptance: `tddy-session-lifecycle/tests/start_task_log_acceptance.rs` (6 tests over an
in-process streamed start), `tddy-agent-launch/tests/start_task_log_lines.rs` (11 renderer tests),
`tddy-task/tests/task_log_tags.rs` (6 tests), and `read_task_output_answers_a_lines_tag` in
`tddy-daemon-sandbox/tests/task_service_log_acceptance.rs`. CI on the wrapped head: Rust tests
15989/15989, Rust e2e 591/591, web shards pass (1050 + 1429 + 1639), LiveKit e2e 83/83.

Backlog: no `docs/dev/todo/` entry is deleted by this wrap. The changeset's prerequisites stay as
recorded — `2026-10-03-start-phases-and-code-index-warm-skip-sandboxed-tool-and-split-starts.md`
(⚠ DURING: sandboxed, tool and split starts emit no phases; the log renders whatever a start
emits) and `2026-08-01-session-attach-ui-follow-ups.md` (ℹ ANSWERED for this streak: the streak
reads a start's log on the host that holds it) both remain open for their own owners.

Code issues: none is claimed by this PR and none is closed by it. The file-length gate measured
`packages/tddy-agent-launch/src/session_coordinate_handlers.rs` at 512 → 511 production lines —
already over the 500 budget before this PR and not grown by it; every other node of `#start-tab`
touches the same file, so its decomposition is recorded in
`packages/tddy-agent-launch/docs/code-issues/oversized-file-session-coordinate-handlers.md` for the
post-stack sweep instead of splitting here.
