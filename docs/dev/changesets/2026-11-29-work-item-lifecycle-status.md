# 2026-11-29 — Explicit work-item lifecycle statuses (done, on-hold, blocked)

**Type:** Feature

A work item's `internal_status` gains a typed, closed set of explicit lifecycle
statuses an operator or orchestrator sets — `done` (finished without a merge),
`on-hold`, `blocked` (a reason note required), `merged`, `closed` — beside the
derived reading (`needs-repoint`, `has-conflicts`, `ready-to-merge`,
`up-to-date`, `merged`) it outranks. An explicit status is stored with
`source = "override"`, so the existing override-wins reconciliation keeps it
across every refresh; `derived` clears it back to derivation. The derived-only
kinds are never settable, and every refusal names the settable kinds plus
`derived`.

Every write path shares the same rules, in `tddy_work_queue::internal_status`:

- **Agent tool** `work_item_set_status` validates the request before anything is
  written (`parse_status_request` → `apply_status_request`), and its JSON schema
  lists the kinds as an `enum`.
- **RPC** `SetWorkItemStatus(item_id, kind, note)` on
  `work_queue.WorkQueueService`, wired like `SetWorkItemLabels` (proto →
  `tddy-work-queue` handler trait → `rpc/service.rs` → daemon-rpc
  `work_queue/annotations.rs` → generated TS in `tddy-client-web` and
  `tddy-rust-typescript-tests`), answering the queue after the change.
- **Web UI** (`tddy-workqueue-web`): a `done` item wears a green ✓
  (`work-item-done-mark-<id>`), `on-hold` and `blocked` render as compact chips
  in #1074's style with the reason as tooltip, `done`/`merged`/`closed` rows are
  dimmed and `data-finished` and fold away behind a **Hide finished** checkbox,
  and each row's header carries a status menu
  (`work-item-status-select-<id>`) reachable without expanding the row —
  `blocked` asks for a reason first (`work-item-status-note-<id>` +
  `work-item-status-apply-<id>`, disabled while the note is blank), any other
  kind applies at once, `derived` clears. The view wires it to the RPC
  (`useWorkQueueMutations`), showing a refusal on the row it acted on.

Feature documentation: [docs/ft/coder/pr-stacking.md § Explicit lifecycle
statuses](../../ft/coder/pr-stacking.md). Storybook:
`WorkQueue/WorkItemList/LifecycleStatuses`.

## Validation results (scoped local gates)

- `cargo fmt --all -- --check` clean; `./dev cargo clippy -p <pkg>
  --all-targets --locked -- -D warnings` clean for tddy-work-queue,
  tddy-tool-engine, tddy-daemon-rpc, tddy-service (and tddy-task,
  tddy-session-activity after the drive-by fixes below).
- `./test -p tddy-work-queue` — 18 suites, 0 failures, including
  `lifecycle_status_unit.rs` (10 tests).
- `tddy-daemon-rpc`: the five new `work_item_set_status` acceptance tests and
  all five `work_item_lifecycle_status_rpc_acceptance` tests pass.
- Cypress component, one spec at a time:
  `WorkItemLifecycleStatusAcceptance` 8✓, `WorkQueueRowOverflowAcceptance` 5✓,
  `WorkQueueVerticalLayoutAcceptance` 8✓, `WorkQueueViewAcceptance` 1✓,
  `WorkItemAnnotationsAcceptance` 2✓, and after the master merge
  `PrStackBaseSyncStatusAcceptance` 12✓, `PlannedPrRowInternalStatusAcceptance`
  3✓. TypeScript: `tsc --noEmit` clean in tddy-workqueue-web, tddy-storybook,
  tddy-client-web; `scripts/generated-code.sh check` green.

## File-length gate (500 production lines)

- `WorkQueueView.tsx` was 484 → 506; decomposed into
  `useWorkQueueMutations.ts` (361 + 225 production lines, mechanical move, the
  view specs green after).
- `packages/tddy-rust-typescript-tests/gen/work_queue_pb.ts` (3142 → 3197) is
  committed `buf generate` output under the CI drift gate
  (`scripts/generated-code.manifest`) — the generated-code category the gate
  excludes by design; not decomposed.

## Drive-by fixes (this branch, not the feature)

- `tddy-session-activity`: an unused `use tddy_fs::Fs as _;` import
  (`session_deletion.rs`) removed — it failed the workspace `-D warnings` lint
  and predated this branch.
- No `docs/dev/todo/` entry was touched by this work, and no
  `packages/*/docs/code-issues/` record was affected (the open records in the
  touched packages name symbols this change does not reach).
