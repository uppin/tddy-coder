# 2027-01-01 — A Coder target's work item shows its state, and a stalled event feed shows on it

A session on a Coder target now reaches its work item even though nothing runs on the target. The target
keeps a state file, `.tddy/item-state.json`, and the daemon holding the session reads it every 15 s and
whenever the session speaks, writing what changed to the item's signals — on this daemon or, when the queue
is on another, through the direct queue call. The same read watches the hook log against what the daemon's
follower has delivered: a follower more than 60 s behind, or reads failing for more than 2 minutes, put
*events stalled since HH:MM UTC* on the item in danger and wake the queue's owner, so a silent stall is no
longer silent. See
[pr-stacking.md § Item state from a Coder target](../pr-stacking.md#item-state-from-a-coder-target-added-2027-01-01-queue-truth-512).
