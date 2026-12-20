# A session start keeps its progress as its task's log - PRD

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#start-tab` — n1 of 8 (branch `feature/start-tab/task-log`)

## Affected Features

- **Primary**: [background-tasks.md](../background-tasks.md) § Session starts run as tasks — a
  streamed start becomes a kept, labelled task with a line log and a result.
- **Related**: [background-tasks.md](../background-tasks.md) § the line log — a log line can carry a
  machine-readable tag.
- **Related**: [project-concept.md](../project-concept.md) § Asynchronous session start — the start
  record a web viewer can read, beside the orchestrator's ledger.

## Summary

Every streamed session start (`StreamStartSession`, the `start_session` task) writes what it does
into its task's line log, as one human-readable line per event, each tagged with the structured
event it came from. The task is kept for 24 hours (persisted, restored after a daemon restart),
carries labels naming its owner, project, agent and target, and records the session it created as
its result.

## Background

A start is observable today only by whoever holds its `StreamStartSession` response stream (or, for
an orchestrator's start, through the ledger file on the orchestrator's host). The `start_session`
task is spawned with no log, no labels and the 5-minute default retention, so `ReadTaskOutput` and
`WatchTask` on it answer "task has no line log". A start on a Coder target that takes minutes is
invisible to anyone who did not start it, and to the starter once they navigate away. This node
makes the task itself the durable record of the start, which the rest of `#start-tab` lists and
renders.

## Proposed Changes

### What's Changing

1. **Tagged log lines** (`tddy-task`). A log line may carry a tag: a `kind` and string
   `attributes`. `TaskLog::append_tagged` writes one; tags are persisted with the line, read back
   after a restart, returned by `ReadTaskOutput`/`GrepTaskOutput` and followed by `WatchTask`
   (`TaskLogLine.tag`). Untagged lines are unchanged.
2. **The start task is kept, labelled and logged** (`tddy-agent-launch`). A streamed start is
   spawned with a line log, `Retention::Kept`, and labels: `os_user` (the start's owner),
   `project_id`, `session_type`, `agent`, `display_name` (when the request names one), `target`
   (when it names one), `orchestrator_session_id` (when started by an orchestrator).
3. **Every start event becomes one line**, in the order it was sent, tagged:

   | Event | Text (example) | Tag kind | Attributes |
   |---|---|---|---|
   | phase begin | `Cloning repository…` | `start.step` | `step`, `boundary=begin`, `detail?` |
   | phase end | `Cloning repository — done` | `start.step` | `step`, `boundary=end` |
   | clone progress (stage or whole-percent change) | `Receiving objects 42%` | `start.clone` | `stage`, `percent` |
   | remote call started | `▶ mantas-ws: git fetch origin` | `start.call` | `call_id`, `host`, `phase=started` |
   | remote call stderr line | `  remote: Counting objects…` (stream stderr) | `start.call` | `call_id`, `phase=output` |
   | remote call ended | `✓ mantas-ws: git fetch origin (6.8 s)` / `✗ … exit 128 (…)` | `start.call` | `call_id`, `host`, `phase=ended`, `outcome`, `exit_code?`, `duration_ms` |
   | worktree ready | `Worktree feature/x at /…/wt` | `start.worktree` | `branch`, `worktree` |
   | result | `Session 01J… ready` | `start.end` | `state=succeeded`, `session_id` |
   | failure / cancel | `Start failed: <message>` / `Start cancelled` | `start.end` | `state=failed\|cancelled`, `error?`, `code?` |
   | result refusing a taken branch | `Start failed: the branch <b> is already used by session <id>` | `start.end` | `state=failed`, `error`, `branch`, `owner_session_id`, `suggested_branch` — and the task ends failed |

   Keep-alives and attachment-staging progress write no line.
4. **The result names the session**: a succeeded start sets its task result to
   `{"session_id": "<id>"}`, so `GetTask` answers which session it created.

### What's Staying the Same

- `StreamStartSession`'s events, order and terminal semantics; cancel through `CancelTask`.
- The orchestrator's start ledger and `GetSessionStart`.
- The unary `StartSession` (it is not a task and gains no log).
- A start forwarded to a peer: its task — and so its log — lives on the peer.

## Impact Analysis

### Technical Impact

- `tddy-task`: `LogLine.tag`, `LogTag`, `TaskLog::append_tagged`, jsonl encoding/decoding.
- `tddy-service/proto/tasks.proto`: `TaskLogLine.tag` (`TaskLogTag { kind, attributes }`).
- `tddy-daemon-sandbox`: `log_line_to_proto` maps the tag.
- `tddy-agent-launch`: the start task spec, a new `start_task_log` renderer, the result.
- Kept starts are persisted under the registry store (`<root>/<task_id>/{task.json,log.jsonl}`);
  a start's log is small (tens to a few hundred lines; the 8 MiB log cap applies).

### User Impact

None visible by itself beyond the Tasks UI: a start task now shows its output there. The list rows
and the Progress tab come in later `#start-tab` nodes.

## Implementation Plan

See the changeset `docs/dev/1-WIP/2026-12-20-start-tab-task-log.md` (numbered green steps).

## Acceptance Criteria

- [ ] A tagged line round-trips through the log, its jsonl persistence (restore after restart), and
  `ReadTaskOutput`/`WatchTask` (`TaskLogLine.tag`).
- [ ] A streamed start's task has a line log, is kept, and carries the owner/project/agent labels.
- [ ] Its log holds, in order, a tagged line per step begin and end, per clone-progress change, per
  remote call start, stderr line and end, and a final `start.end` line.
- [ ] A succeeded start's result is `{"session_id": …}` and its last line is `start.end
  state=succeeded`.
- [ ] A failed start's last line is `start.end state=failed` with the error; a cancelled one
  `state=cancelled`.
- [ ] A start still running when the daemon restarts is restored failed, with its log kept.

## References

- Streak `#start-tab`; nodes that read this log: n3 list-starts (latest line, state), n5
  progress-tab (steps and lines).
- [background-tasks.md](../background-tasks.md), [project-concept.md](../project-concept.md),
  [session-agent-roster.md](../session-agent-roster.md) § A start has a deadline.
