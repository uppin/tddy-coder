# 2026-12-20 — Forgetting a kept task

**Type:** Feature

`TaskRegistry::forget` removes a task and, when the registry has a store, drops its kept
record, so a dismissed session start leaves neither the task nor its stored log behind.
Pinned by `forgetting_a_kept_task_removes_it_and_its_stored_record` in
`tests/kept_tasks_acceptance.rs`. Cross-package record:
[start-tab list-starts](../../../../docs/dev/changesets/2026-12-20-start-tab-list-starts.md).
