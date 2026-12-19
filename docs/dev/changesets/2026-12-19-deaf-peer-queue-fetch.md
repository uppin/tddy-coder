# 2026-12-19 — Work-queue fetches time out and never prompt (#deaf-peer 5/5, PR #1262)

**Type:** Bug fix · **Packages:** `tddy-work-queue` (consumes `tddy-git`'s runner from #1257, unchanged)

The queue's two fetches — `CommitFlow::fetch` and the pull/rebase `fetch_ref` —
run through `tddy_git::{remote_git_command, run_bounded_remote_git}`: batch-mode
ssh, own session, null stdin, killed with the process group at the
`git.network_timeout_secs` bound. A remote that never answers fails at the bound
naming it, instead of holding a blocking-pool thread forever.

Deferred: the queue's pushes (`push_branch`, `force_push_with_lease`) still run
raw git
(`docs/dev/todo/2026-12-19-deaf-peer-queue-fetch-pushes-still-raw-git.md`).
No backlog entry resolved here — the referenced
`2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md`
stays open.

Code issues at wrap: both open `tddy-work-queue` records name code this node did
not touch — stay open unchanged.
