# 2027-01-01 — A bus subscriber records each session's lifecycle on its work item

**Type:** Feature

`queue_state_sync` (`#queue-truth` 1/12): `SessionLifecycleSubscriber` maps a session's own notifications to a
lifecycle and hands it to the recorder of its OS user; `QueueActivityPublisher` raises the queue's changes on
the bus as `work_queue` activities of the owner; `ChangesetItemResolver` finds a session's item through its
changeset and the owner's queue. The module depends on the work-queue `:api` only; `tddy-daemon` builds the
recorders. The `agent_run_record_acceptance` end-stamp test awaits the recorder's stop instead of reading
the stamp while it is still being written.
