# Explicit work-item lifecycle statuses

## Today
`internal_status` is derived (`needs-repoint`, `has-conflicts`, `ready-to-merge`, `up-to-date`, `merged`)
or a free-text override written by `work_item_set_status`. There is no recognised "done".

## After
- **Typed set** (`tddy_work_queue::internal_status::ExplicitStatus`): `done` (finished without a merge,
  e.g. an investigation), `on-hold`, `blocked` (a reason note is required), `merged`, `closed`.
  Settable kinds are exactly those; derived-only kinds (`needs-repoint`, `has-conflicts`,
  `ready-to-merge`, `up-to-date`) are not settable. `done`, `merged`, `closed` are *finished*.
- **Precedence**: an explicit status is stored with `source = "override"`, so it outranks every derived
  status and survives refresh (existing `reconcile_internal_status`).
- **Tool** `work_item_set_status`: `parse_status_request` validates `kind` (unknown → error listing the
  allowed kinds plus `derived`); `kind: "derived"` clears an explicit status back to derived
  (`apply_status_request`). The tool schema lists the kinds as an `enum`.
- **RPC** `SetWorkItemStatus(item_id, kind, note)` on the work-queue service, mirroring
  `SetWorkItemLabels` (proto → `rpc.rs` → `rpc/service.rs` → daemon-rpc `work_queue/annotations.rs`
  or sibling → client-web gen), so the row can set/clear from the UI. Both paths use the same
  `parse_status_request` / `apply_status_request`.
- **UI** (`tddy-workqueue-web`): `done` → green ✓ mark `work-item-done-mark-<id>`; `on-hold` → chip
  "on hold", `blocked` → chip "blocked" (note as tooltip), in the compact chip style of #1074
  (`data-chip="status"`); finished rows get `data-finished="true"` and are dimmed; a
  `work-queue-hide-finished` checkbox hides them; each row has a status `<select>`
  (`work-item-status-select-<id>`, options done/on-hold/blocked/merged/closed/derived) — choosing
  `blocked` reveals `work-item-status-note-<id>` + `work-item-status-apply-<id>` (disabled while the
  note is empty); the row calls `onSetStatus(itemId, kind, note | undefined)`.

## Acceptance
- `packages/tddy-work-queue/tests/lifecycle_status_unit.rs`
- `packages/tddy-workqueue-web/cypress/component/WorkItemLifecycleStatusAcceptance.cy.tsx`
- plus tests the implementer adds for the RPC and the tool schema, and a Storybook story
  (`WorkQueue/WorkItemList/LifecycleStatuses`).
