# 2026-12-04 — A session room over a folder that is not a git repository stops running git on it

**Type:** Fix · PR [#1135](https://github.com/uppin/tddy-coder/pull/1135) (`#bounds` 3/13)

`checkout_probe::probe_checkout` reads a checkout's `.git` without a subprocess: `Repository`,
`NoGitDir`, or `MissingGitDir` (a `.git` file naming a gitdir that does not exist — a pruned
worktree, the state a project-home session is left in under `.worktrees/<project>/homes/<id>`).
`LocalCheckout::measure` returns `Measurement::NotARepository { reason }` for the first two before
any git runs. The room opens with an empty snapshot and logs the reason once; its poll stops
measuring and keeps tailing the session's activity log; seeding the uncommitted state gives up
after a definite no-git-dir probe. A real repository measures exactly as before, and a missing
directory still measures `Gone`.

Checkout measurement (`MeasuredWorktree`, `Measurement`, `WorktreeSource`, `LocalCheckout`) lives
in `session_room::checkout_measurement`; `session_room.rs` is 2,663 production lines (master:
2,682), so this PR did not grow the oversized file it touches.

Code issues reconciled by measurement:

- `complexity-session-room-run` — **closed**. `SessionRoomPoll::run` was 79 lines on master
  (threshold 60); this PR's poll arms took it to 92, and extracting
  `SessionRoomPoll::finish_measured_tick` (engine `extract_method`, with the generated signature
  hand-corrected under the operator's 2026-12-04 ruling) brought it to **60 lines, nesting 4** —
  no threshold breached. The record is deleted with these final numbers as its audit trail.
- `oversized-file-session-room` — **narrowed, stays open**: 2,874 at detection, 2,682 on master,
  2,663 after this PR (−19). Still 5.3× over the 500-line budget; the remainder is the standing
  split designed in that record.
