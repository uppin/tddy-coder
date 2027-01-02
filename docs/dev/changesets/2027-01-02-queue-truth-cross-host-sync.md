# 2027-01-02 — Item state written across hosts by a direct call, retried and never dropped

**Type:** Feature

`#queue-truth` 4/12 (`cross-host-sync`). A session's state reaches its work item when the queue is held by
another daemon: a routing door, a durable outbox (latest write per item and key, retried 1 s → 60 s, never
dropped), a host-side service that applies each (origin, sequence) once, and a route-failure notice after two
minutes. The call rides `ExecuteTool` under the internal name `tddy.queue.ApplyItemSignals`, served like the
relay's names, instead of a new proto service. A session of another host's orchestrator names its item
`session:<id>`. The outbox record and the call's wire form are in `tddy-changeset-format`.

Packages: `tddy-work-queue` ([architecture](../../../packages/tddy-work-queue/docs/architecture.md)),
`tddy-changeset` ([architecture](../../../packages/tddy-changeset/docs/architecture.md)),
`tddy-daemon-rpc` ([architecture](../../../packages/tddy-daemon-rpc/docs/architecture.md)),
`tddy-session-lifecycle`, `tddy-daemon`. Product: [pr-stacking.md § Item state across
hosts](../../ft/coder/pr-stacking.md#item-state-across-hosts-added-2027-01-02-queue-truth-412).

Open: [give queue sync its own proto service](../todo/2027-01-02-give-queue-sync-its-own-proto-service.md).
