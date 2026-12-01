# 2026-12-01 — Work-queue rows stay readable, state their status, and offer only what applies

**Type:** Bug Fix

At the sidebar's narrowest width a row's title was cut to a few characters, every status menu showed
an empty box, and an unstarted child of an unstarted parent offered "Repoint to origin/master", a
warning-coloured Start and a permanent amber warning box — presenting a normal wait as a dead end.

- The row's title toggle keeps a 120px floor at a 380px panel and carries the full title as its
  tooltip; the header controls give way first, and the files badge and every indicator hold their
  width (`flex-shrink-0`), so no two header controls intersect.
- `WorkItemStatusControl` never shows a blank value: its resting entry reads the queue's current
  status in words — a derived kind in words ("ready to merge", "needs repoint"), "not started" for
  an item with neither branch nor status, "derived" otherwise.
- `WorkItemList` no longer offers Repoint for a lone `parent-has-no-branch` blocker: that blocker is
  a planned child's normal wait, and repointing would drop its real parent. A merged predecessor and
  every other unresolvable base still offer it.
- A node whose only blocker is `parent-has-no-branch` shows the plain Start button — no warning
  variant, no alert icon, no always-visible warning box — beside a small wait trigger
  (`work-item-start-waiting-<nodeId>`) whose popover (`work-item-start-waiting-popover-<nodeId>`)
  names the parent and closes on Escape, an outside click or a second click. A parent on another
  host whose branch is not yet fetched yields the same blocker kind and reads the same way.
  Every other blocker kind keeps the warning Start and the warning box.

Product decisions recorded as D44 in
[pr-stack-live-status](../../../../docs/ft/coder/pr-stack-live-status.md) (amending D17, D22, D42).
