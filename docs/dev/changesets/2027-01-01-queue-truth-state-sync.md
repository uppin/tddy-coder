# 2027-01-01 — The queue's own state: item signals, the change log and the session lifecycle source

**Type:** Feature

`#queue-truth` 1/12. `WorkItem.signals` and `WorkQueue.changes` (`tddy-changeset-format`, serde-additive);
`tddy-work-queue-rules::item_signals` (apply, diff, limits, change-log ring, wake rule, lifecycle reading);
`tddy-work-queue`'s `StoreStateSync` door and `QueueLifecycleSync` over the ports of `api/state_sync.rs`
(`QueueStateSync`, `QueueActivitySink`, `SessionItemResolver`, `SessionLifecycleRecorder`);
`tddy-session-lifecycle`'s `queue_state_sync` adapter (bus subscriber, activity publisher, changeset-based
resolver), composed per OS user in `tddy-daemon`'s `open_shared.rs`; the signals on the queue row
(`tddy-workqueue-web`, story in `tddy-storybook`). Documented in
[pr-stacking.md](../../ft/coder/pr-stacking.md#item-signals-and-the-change-log-added-2027-01-01-queue-truth-112),
[session-notifications.md](../../../packages/tddy-session-activity/docs/session-notifications.md) and
[architecture.md](../../../packages/tddy-work-queue/docs/architecture.md).

Decisions kept: signals are a separate keyed list, not reserved badge keys; the change log lives in the
record; the door, not a file-diff observer, announces; the bus adapter is in `tddy-session-lifecycle`
because `tddy-daemon` is wiring only, and reaches the door through a port because a deep module may not
depend on another's implementation; the flaky `agent_run_record_acceptance` end-stamp test awaits the
recorder's stop instead of polling. Deferred:
[the existing activities are published beside the door](../todo/2027-01-01-work-queue-activities-not-yet-on-the-state-door.md).
