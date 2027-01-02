# 2027-01-01 — A work item shows what tddy knows about it: item signals, the change log and session lifecycle

The work queue keeps state the daemon owns, apart from the agent's badges: **signals** on each item (keyed,
toned, attributed to the source that set them, never writable by an agent) and a **change log** of the
queue's last 200 changes. Every write goes through one door that writes only on a real change and announces
each change to the queue's owner as a `work_queue` activity, so the revision — and with it `WatchWorkQueue`
and the queue view — moves only when something changed. The first source is the session lifecycle of the
item's own session: waiting on a permission prompt or a question, idle after its turn, running, ended with
its outcome (same host). The queue view shows the signals on the row, marked as tddy's. See
[pr-stacking.md § Item signals and the change log](../pr-stacking.md#item-signals-and-the-change-log-added-2027-01-01-queue-truth-112).
