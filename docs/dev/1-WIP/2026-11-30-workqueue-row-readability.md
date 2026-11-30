# Changeset: work-queue rows stay readable, state their status, and offer only what applies (n22)

**Status:** red (planning + failing tests). **Scope:** `packages/tddy-workqueue-web` (+ one story in
`packages/tddy-storybook`). **PRD:** `docs/ft/coder/pr-stack-live-status.md` (D16/D17/D22/D42 amended below).

## Evidence

Operator screenshot, 2026-11-30 08:07 (work item n22's upload): at the sidebar's width rows n18/n19/n20 read
"fix(accounts): an …", "fix(remote-shell): …", "fix(re…"; every status `<select>` is an empty box; n20 (an
unstarted child of the unstarted n19) shows **Repoint to origin/master**, a warning-coloured Start (⚠) and a
large orange box "… has not created its branch yet" under its header.

## Root causes (State A)

| Defect | Cause in code |
|---|---|
| Titles cut to a few chars | `WorkItemRow` toggle is `min-w-[4rem] basis-[4rem]`; badges, status select, Repoint button and CTA take the rest. No `title` attribute. |
| Empty status box | `WorkItemStatusControl` maps every non-settable kind (derived `ready-to-merge`, none) to `<option value="">` with empty text. |
| Repoint on an unstarted child | `WorkItemList`: `canRepoint = blockers.length > 0 \|\| merged parent`. The `parent-has-no-branch` blocker is the *normal waiting* state of a planned child, not a dead end (D17 targeted unresolvable bases). Repointing it would drop its real parent. |
| Alarm for a normal wait | Same blocker turns Start into `variant="warning"` + ⚠ (D42) and renders the always-visible amber footer `work-item-start-warning-<id>` (D22). That footer is the "tooltip" in the screenshot: it is in-flow, not a tooltip, so it never closes. |
| Icon overlap | Header is `flex-nowrap` with shrinkable badge span; when squeezed the paperclip and `?` collapse onto each other. Freeing width (no Repoint, wider title floor) and `flex-shrink-0` on each icon removes the overlap. |

## State B

1. **Title**: toggle keeps ≥ 120px at a 380px panel (design floor; the earlier 100px at 420px stays) and carries
   `title={node.title}`. Controls give way first (status select may shrink to an icon-width, Repoint is gone in
   the waiting case).
2. **Status control**: the empty option is replaced by the current reading as the selected option's label —
   the derived kind in words (`ready-to-merge` → "ready to merge", `needs-repoint` → "needs repoint"), or
   "not started" for an item with no branch and no status, else "derived". Never blank.
3. **Repoint**: `canRepoint` ignores the `parent-has-no-branch` blocker. Still offered for a merged predecessor
   and for the other blocker kinds (no ancestor branch with no blocking parent, remote missing) — D17 kept for
   real dead ends.
4. **Waiting is not an alarm**: when the *only* blockers are `parent-has-no-branch`, Start renders as the plain
   ▶ (default variant), no amber footer, and a small neutral trigger `work-item-start-waiting-<id>` opens a
   popover `work-item-start-waiting-popover-<id>` naming the parent ("waits on <parent title> to create its
   branch"). It opens on click, closes on Escape / outside click / second click, and is anchored so it does not
   cover the row's title. Other blocker kinds keep D42's warning Start + D22's footer unchanged.
5. **Icons**: files badge and every indicator are `flex-shrink-0`; no two header controls intersect.
6. **Bracket**: unchanged mechanism (ResizeObserver per row); pinned so taller/changed rows keep alignment.

### PRD amendments to record at wrap
- D17: `parent-has-no-branch` alone does not make a node repointable.
- D22/D42: a node that only waits on its parent is not "blocked" for presentation — plain Start + popover.

## Tests (red)

`packages/tddy-workqueue-web/cypress/component/WorkQueueRowReadabilityAcceptance.cy.tsx` — 13 tests at 380px,
fixture = the screenshot. **9 fail** (title width, title hover, 3 status-value, no repoint on child, plain
start, popover open/close, popover not covering title). **4 pass today as regression guards**: icon
non-overlap ×2 (the fixture does not reproduce the overlap without the Repoint button's exact width; they guard
the re-layout), no repoint on an unstarted root, bracket spans parent→child.

Story: `WorkQueue/WorkItemList › ReadableRowsOnAnUnstartedChain` (same states: unstarted child of unstarted
parent, shared-prefix titles, attachment + `?`, derived status with no explicit one).

Existing specs to re-run at green (may need expectation updates): `WorkQueueRowOverflowAcceptance`,
`WorkItemLifecycleStatusAcceptance`, `PlannedPrListStartSessionDirectMountAcceptance` (start-warning / repoint
assertions), `WorkItemFilesAcceptance`, `bun test src` (`startBlockers`).

## Open questions
- Should the "waiting" reading also apply when a parent is on another host whose branch is not fetched
  (D42's false negative)? Plan: yes — same blocker kind, same neutral presentation; the daemon still gates.
- Expand chevron + drag handle on every row (defect 6): kept as-is; the item asks only that the bracket stays
  aligned. Flag for the operator if they want the chevron hidden for rows with no details.
