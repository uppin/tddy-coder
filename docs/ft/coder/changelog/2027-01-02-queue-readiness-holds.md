# 2027-01-02 — A ready item says when something holds it back: CI slots, lane cap, disk floor, host shutdown

The queue now carries limits the owner sets — CI slots, a lane cap and a disk floor, with `work_queue_set_limits`,
the `SetWorkQueueLimits` RPC or the queue toolbar's limits popover — and holds an item whose needs are met
while a limit is reached, its host is low on disk, or its host is about to shut down. The reason shows as
`held: …` in waves and status and on the row, and the Start button warns with it; Start stays available,
since a hold is readiness and not enforcement. Holds are evaluated when a session's lifecycle changes, a host
roster updates or the limits are edited. The CI-slot count waits for the GitHub inbox's running checks
(`#queue-truth` 7/12). See [pr-stacking.md § Readiness
holds](../pr-stacking.md#readiness-holds-added-2027-01-02-queue-truth-612).
