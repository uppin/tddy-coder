# 2026-11-29 — Explicit work-item lifecycle statuses

A work item's status is no longer only the queue's own reading of its pull
request. The operator and the agent can set an explicit lifecycle status from a
closed set — `done` (finished without a merge), `on-hold`, `blocked` (with a
required reason), `merged`, `closed` — which outranks every derived status and
survives each refresh, and can be cleared with `derived` so derivation takes
over again. The derived kinds themselves are never settable.

The agent sets it through `work_item_set_status` (its kinds are an `enum` in the
tool schema; a `blocked` status without a reason is refused) and the web rows
through the new `SetWorkItemStatus` RPC. In the stack view, a done item wears a
green check, on-hold and blocked items wear compact chips with the reason as
tooltip, finished rows are dimmed and fold away behind a **Hide finished**
checkbox, and each row's header carries a status menu reachable without
expanding the row — `blocked` asks for a reason first.

Feature documentation: [pr-stacking.md](../pr-stacking.md) § Explicit lifecycle
statuses.
