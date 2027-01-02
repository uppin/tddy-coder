# 2027-01-02 — `work_item_report` from a worker on a remote orchestrator's host is untested

**Category:** Test gap
**Source:** changeset `2027-01-02-queue-truth-session-reports` (PR #1707, `#queue-truth` 11/12), recorded under its `## Decisions`.

A worker whose orchestrator's queue is held by **another** daemon reports with `tddy-tools report --queue <owner> --item <id> --host <queue host>`;
the worker's own daemon serves it on `report_to_a_queue_on_another_host` (`tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs`) before the generic forward.
Not shown by any test:

- **Admission.** That the call is admitted for such a worker. Its records give it no access on its own host (it owns no queue there and no item of a local
  queue links it), so `work_queue_caller_of` returns none and the tool is not advertised to it; the report path runs ahead of that gate, and whether an
  earlier gate (role or tool admission) lets the call reach `run_stack_tool` is read from the code, never run. The unit tests of `report_ops::run_on_another_host` stand
  in a resolver and a port; the acceptance test runs `SessionReports` with an in-process route.
- **The record.** That a session started from another host's orchestrator carries `orchestrator_session_id` and `orchestrator_daemon_instance_id` in its changeset, so
  `ChangesetItemResolver::routed_item_of` names the queue and host the call must match.
- **`--host`.** Without it a remote-queue report is treated as local and refused.

Done when a two-host daemon suite (as `stack_plan_tools_acceptance` builds two hosts) reports from the worker's host and reads the signal on the queue's host, with the
queue host's daemon down and back up for the outbox.
