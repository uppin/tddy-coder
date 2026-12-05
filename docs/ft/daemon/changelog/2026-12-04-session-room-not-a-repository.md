# 2026-12-04 — A session room over a folder that is not a git repository stops running git on it

A session room whose local checkout exists but is not a git checkout — a plain directory, or a
linked worktree whose gitdir was pruned (the project-home state under
`.worktrees/<project>/homes/<id>`) — is told apart from a repository before any git runs. The
room opens with an empty snapshot and logs the reason once; its poll stops measuring the checkout
and keeps broadcasting the session's agent activity, and it no longer runs five failing git
commands on every poll tick or retries seeding the uncommitted state. Rooms over real
repositories measure and announce changes as before.
