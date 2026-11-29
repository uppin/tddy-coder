# 2026-11-29 — Typed explicit lifecycle statuses in `internal_status`

**Type:** Feature

`tddy_work_queue::internal_status` gains the explicit lifecycle statuses:
`ExplicitStatus` (`Done`, `OnHold`, `Blocked`, `Merged`, `Closed`, with `ALL`,
`kind()` and `is_finished()` — done/merged/closed are *finished*),
`StatusRequest` (`Set` / `ClearToDerived`), `parse_status_request` (a `blocked`
status requires a non-blank reason; an unknown or derived-only kind is refused
with the settable kinds listed) and `apply_status_request` (a `Set` replaces
whatever stood there; a clear drops an override and leaves a derived status
alone). `set_item_status` applies a request to a queue item, refusing an item
the queue does not hold.

The derivation and override-wins reconciliation already here are unchanged: an
explicit status is stamped `source = "override"`, so `reconcile_internal_status`
keeps it across every refresh.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-29-work-item-lifecycle-status.md).
