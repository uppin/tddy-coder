# Changeset: workqueue-revamp-ui

The Work Queue pane, revamped for phone screens (Samsung Galaxy S3 360×640 up to iPhone 14 Pro Max
430×932, plus the 440px desktop sidebar), iterated with the operator in Storybook
(`WorkQueue/WorkQueuePane` → `Revamp*` stories; `Current*` keeps the pre-revamp composition).

## Responsibility

- One-line top bar (`WorkQueueStatusBar`): Hosts summary (active / stopped, yellow while a host starts
  or stops), then the pending-waits and Automations icons on the right; each opens its full section in
  a `HoverPopover` (hover on desktop, tap to pin on phones).
- Work-item rows: the full title, wrapping, with the PR number and its checks glued to its last word;
  a leading status icon whose shape is the task's status and whose colour is its session's activity;
  the drag handle and a "⋯" menu stacked at the row's end; a second line only when it has badges.
- Row "⋯" menu: Propagate onto parent; Set status (the settable kinds and `derived`).
- Queue toolbar (`WorkQueueToolbar`): "+ New task", and a "⋯" menu with Show/Hide stack relations and
  Land waves.
- Finished tasks hidden by default, "Show finished (N)" at the tail; shown anyway when nothing
  unfinished is left.

## Boundaries

- UI only: no Rust, no proto, no daemon change.
- `SessionWorkQueueTab` (`tddy-session-web`) mounts `WorkQueueStatusBar` in place of the stacked
  Hosts / pending waits / Automations sections, and feeds the session activity to the queue.

## Decisions

- **The bar replaces the stacked sections in the real pane at PR time** (agent, 2026-12-31): the
  operator asked for the PR, which settles the design, so `SessionWorkQueueTab` mounts the bar and its
  three pane specs open the bar's popovers instead of reading stacked sections. Alternative: ship the
  bar in Storybook only and wire it later (rejected: the revamp would not reach the product).

- **Status menu moved into the row's "⋯" menu** (orchestrator, 2026-12-31). The status `<select>` was
  first hidden pending a decision; skipped tests were not acceptable, so "Set status" lives in the row's
  "⋯" menu as a list with the same options (done, on hold, blocked, merged, closed, derived), the same
  reason-then-Apply flow for `blocked`, and the current reading at its head (never blank). The seven
  tests that drove the `<select>` now drive the menu. Alternatives: keep the select on line 2 (rejected
  by the operator: noise on every row); a submenu (rejected: an extra hop on a phone).
- **"⋯" opens like a tooltip** — on hover with a mouse, pinned by a tap — and sits under the drag
  handle on line 1, so it takes no line of its own (operator: the dots took vertical space).
- **PR-stack relations hidden by default** (operator), toggled from the queue "⋯" menu. Hidden
  relations still bind their tasks (no drag); only the drawing and its gutter go.
- **Status icon in front, colour from the session** (operator): the host hands the activity in as a
  value — `renderSessionActivity(sessionId, paint)` replaces `renderSessionIndicator(sessionId)` —
  because `tddy-workqueue-web` cannot depend on `tddy-session-web`; `SessionIndicatorState` is the
  session-web render-prop that reads it. A task with no session keeps the Play/Start button in that
  slot, as the only way to start one.
- **Row toggle is an inline `role="button"` span** (Enter/Space), not a `<button>`: a button is an
  unbreakable box, so the PR number could never share the title's last line.
- **Checks pill inline after the PR number**, not floating above the card edge: a floating pill would
  cover a wrapped title.
- **Waiting-on-parent hourglass on line 2**, so its popover never covers a wrapped title.
- **Hosts counts**: active = reachable and running-or-unknown power (daemons report unknown); stopped
  = stopped, failed or unreachable; starting/stopping counted separately under the yellow dot.
