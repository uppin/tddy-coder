# 2027-01-02 — Pull-request changes become item changes

**Type:** Feature

`#queue-truth` 7/12. `tddy-work-queue-rules::pr_changes` (a PR snapshot as the four `pr.*` signal writes;
`assigned_prs`); `tddy-work-queue`'s `QueuePrSync` over the `PrSnapshots`, `QueuePrAssignments` and
`QueuePrSyncs` ports of `api/state_sync.rs`; `tddy-session-lifecycle`'s `svc_queue_pr_wiring` (the host's
GitHub inbox as `PrSnapshots`); composed in `tddy-daemon`'s `runtime/queue_pr.rs` (`QueuePrHost`, one sync per
OS user, one inbox subscription per repository with an assigned PR); `tddy-daemon-rpc`'s assignment hooks
reconcile the queue's own sync in place of the owner's `PrWatcher` subscription, and `start_queue_pr_syncs`
re-arms every queue that carries a PR at daemon start. Documented in
[pr-stacking.md](../../ft/coder/pr-stacking.md#pr-state-on-the-item-added-2027-01-02-queue-truth-712),
[architecture.md](../../../packages/tddy-work-queue/docs/architecture.md) and
[session-notifications.md](../../../packages/tddy-session-activity/docs/session-notifications.md).

The CI-slot hold `readiness-limits` (#1702) deferred is closed here: `ReadinessHoldsSync` counts the items
whose `pr.checks` signal reads running (`pr_changes::items_with_running_checks`), and `QueuePrSync` asks for a
holds refresh (`with_holds_refresh`) after each PR change it writes — wired in `tddy-daemon`'s `queue_pr.rs`
through the `QueueSyncHost` that already implements `HoldsRefresh`. The todo record
`2027-01-02-ci-slot-facts-from-the-inbox.md` and `TODO(readiness-limits)` in `queue_sync/holds.rs` are gone.

Decisions kept: the inbox is followed by events — a reader per repository subscription and one consumer that
reacts at once, a burst together, no timer and no GitHub request of its own — not by a drain loop; the port
takes the edited queue so the daemon names no rules type; the assignment map is not persisted, the stored queues
are re-read at start; the first read of an assigned PR is announced like any other change; a closed PR is a
warning and wakes the owner; an unknown mergeability writes nothing. `PrWatcher` stays for its other
subscribers until it is retired. Deferred: the rest of the queue's activities off the door —
[work-queue activities not yet on the state door](../todo/2027-01-01-work-queue-activities-not-yet-on-the-state-door.md).
