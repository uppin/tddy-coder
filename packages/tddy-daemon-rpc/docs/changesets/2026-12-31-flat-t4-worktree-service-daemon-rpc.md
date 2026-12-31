# 2026-12-31 — Worktree operations of the daemon's RPC handlers are behind ports

**Type:** Refactor (#1637, `#flat-t4` n23d)

- The handlers run their worktree operations through the ports of `tddy-worktree-service`'s api, and the
  crate names neither that crate's implementation in production nor in its own tests (`P153` cut).
- A host given no operations refuses a clean, a removal and a push by name.
- The suites that run the real operations are `whole/worktree-tests`; the base-sync cache lives in
  `work_queue/`.
