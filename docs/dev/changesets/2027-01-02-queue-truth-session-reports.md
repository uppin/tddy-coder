# 2027-01-02 — A session reports its progress to its own work item

**Type:** Feature

**Packages:** `tddy-work-queue` (+ `api`, `rules`), `tddy-tool-engine`, `tddy-daemon-rpc`, `tddy-daemon` (wiring),
`tddy-tools`, `tddy-tools-cli`, `tddy-agent-launch`

- `tddy-work-queue-rules`: `item_reports` — `ItemReport`, `ReportBadge`, `report_writes` (status, note and badges as
  `report.*` signal writes; a badge with empty text clears it) and `ReportRefusal` (empty report, bad badge key, a text
  over the 80 characters a signal may hold — refused before it is sent, so the outbox never holds a batch the door
  would refuse).
- `tddy-work-queue`: `RoutedStateSync::apply_confirmed` — a write to a queue on another daemon is sent now and answers
  only when that daemon has it, else fails naming the daemon and the route's reason with the batch kept in the outbox
  (`apply` stays fire-and-keep); the delivery pass was split so both share one send. `SessionReports` writes a report as
  source `session-report:<session id>`; `HostSessionReports` implements the api port `QueueSessionReports` over the
  routing doors (`RoutedDoors`).
- `tddy-tool-engine`: `work_item_report` (`work_item_report_tools`), `may_report_to`, and the tool offered to an
  addressed session (`is_stack_tool_offered_to`) and to an owner, after the operator-question tools.
- `tddy-daemon-rpc`: `work_queue_tools/report_ops.rs`. A queue held here: checked with `may_report_to`, then written
  through the port. A queue held elsewhere: not forwarded whole — the session's own record
  (`ChangesetItemResolver::routed_item_of`) names the item, and the call must name that queue and host. `RpcHandlers::attach_session_reports` late-binds the port.
- `tddy-daemon`: `QueueSyncHost` is the `RoutedDoors`; `mount` attaches `HostSessionReports`. Wiring only.
- `tddy-tools`, `tddy-tools-cli`: `tddy-tools report`; its acceptance test sits beside `send`'s in `tddy-tools-cli/tests`
  (the binary's package), not in `tddy-tools/tests`.
- `tddy-agent-launch`, the `orchestrate-work` skill and `yolo-streak`: briefs name `tddy-tools report`.
- Flat-deps rows 1, 2, 3, 5 and 6 had not landed: the handler, the routing and the CLI go through today's files, as
  `#queue-truth` 3/12 and 9/12 did, and add no dependency edge.
- Deferred, recorded in [`docs/dev/todo/2027-01-02-queue-truth-report-from-a-remote-orchestrators-host-untested.md`](../todo/2027-01-02-queue-truth-report-from-a-remote-orchestrators-host-untested.md): a worker on a remote orchestrator's host passing tool admission for `work_item_report` is untested.
- Verified on CI only (no local Bazel build or test: the host was near its disk floor).
