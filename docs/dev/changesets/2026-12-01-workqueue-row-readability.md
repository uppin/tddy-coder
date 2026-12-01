# 2026-12-01 — Work-queue rows stay readable, state their status, and offer only what applies

**Type:** Bug Fix

Cross-package: the planned-PR row fix lives in `tddy-workqueue-web`, and the wait popover it needs
is a new radix-based `Popover` primitive exported from `tddy-ui-web` (the package that already
carries `radix-ui`); `tddy-storybook` gained the `WorkQueue/WorkItemList ›
ReadableRowsOnAnUnstartedChain` story reproducing the operator's screenshot at 380px.

The row changes: a 120px title floor with the full title on hover, a status menu that always states
its reading in words, no Repoint and a plain Start with a closable wait popover for a planned child
whose only blocker is its parent's missing branch, and `flex-shrink-0` on the files badge and every
indicator. Decisions recorded as D44 in `docs/ft/coder/pr-stack-live-status.md` (amending D17, D22,
D42). Per-package detail: `packages/tddy-workqueue-web/docs/changesets/2026-12-01-workqueue-row-readability.md`.
