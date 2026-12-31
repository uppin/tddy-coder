# 2026-12-31 — A session room's git runs behind a port

**Type:** Refactor (#1638, `#flat-t4` n23e)

- The worktree api holds `BoundedGit` and `RoomGit`; `GitHostWorktrees` implements them.
- `SessionRoomRegistry::new` takes a `RoomGit`; the daemon passes `GitHostWorktrees`. The room's git
  commands and deadlines are unchanged.
- `tddy-daemon-livekit` names `tddy-worktree-service:api` only. The six suites that run the real
  measurement are in the new wiring part `tddy-daemon-livekit/whole/wiring-tests`.
- `session_room` no longer re-exports `snapshot_worktree` and `snapshot_worktree_within`.
- Allowlist row P120 is cut.
- Lines (production / tests): `tddy-daemon-livekit` 5,631 / 2,955; the wiring part 0 / 2,108;
  `tddy-worktree-service:api` 461 / 126.
