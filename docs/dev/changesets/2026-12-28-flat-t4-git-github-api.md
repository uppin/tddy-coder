# 2026-12-28 — `tddy-git` and `tddy-github-inbox` behind ports, and the GitHub test edges (`#flat-t4` 14)

**Type:** Refactor

- Five deep → deep edges are gone (rows P392, P394, P405, T41, T48). No behaviour changes.
- `tddy-git/api` (new) holds the `GitPlumbing` port and the pure `local_branch_name_for_remote`;
  `tddy-git`'s unit struct `GitCli` implements the port over the existing free functions, and
  `run_remote_git` folds `remote_git_command` + `run_bounded_remote_git` into one call.
- `tddy-github-inbox/api` (new) holds the inbox's value types and the `GithubInboxReads` port;
  `GithubInbox` implements it, and the stack watch is handed back as the opaque
  `StackWatchGuard = Box<dyn Send>`.
- `tddy-work-queue` and `tddy-worktree-service` name only the two interfaces. `repoint_work_item`
  takes a `RepointRequest`, `behind_of` a `GitAt`, and `set_work_item_parents` the plumbing too
  (it shares the realign with a repoint); the daemon passes `tddy-daemon-rpc`'s `git_plumbing()`
  in, through that crate's still-concrete `tddy-git` edge.
- The suites that need the real plumbing or the real inbox live in `whole/wiring-tests` parts
  (`tddy-work-queue/whole/wiring-tests`, `tddy-worktree-service/whole/wiring-tests`), bodies
  unchanged apart from the `use` paths and the plumbing/request call lines.
- The test edges into `tddy-github` closed in place: telegram-control's link suite completes its
  one code through a test-local provider double (T41), and `tddy-tools`' test-only
  `github_api_for` takes a client-builder closure (T48).
- P103 and P341 stay restored (follow-ups GH2 and GT1).

Two adaptations to the plan as written, both forced by master having moved under it: the
`pr_stack_set_parents` and `pr_stack_realign_failure` suites moved with the other real-plumbing
suites (on current master `set_work_item_parents` realigns through `rebase_onto`, so it takes
the plumbing as well), and steps D3/G1 were done ahead of LK1 #1546 rather than after it — the
parts and the test double compose with what LK1 adds, and LK1's rebase resolves the small
registration overlap.
