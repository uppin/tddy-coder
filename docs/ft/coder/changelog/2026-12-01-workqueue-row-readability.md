# 2026-12-01 — Work-queue rows stay readable, state their status, and offer only what applies

- A planned-PR row's title keeps a readable width at the sidebar's narrowest width and shows its
  full text on hover.
- Each row's status menu states the queue's current reading in words — "ready to merge",
  "needs repoint", "not started", "derived" — never an empty box.
- An unstarted child of an unstarted parent reads as what it is, a wait: plain Start button, no
  Repoint, no warning colour, no permanent warning box, and a small trigger beside Start whose
  popover names the parent it waits on and closes again. A parent on another host whose branch is
  not yet fetched reads the same way. Repoint and the warning presentation remain for genuine dead
  ends — a merged predecessor's deleted branch, a base branch missing from `origin`, no ancestor
  branch at all.
