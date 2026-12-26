# 2026-12-26 — Bazel caches are not collected in other OS users' accounts, nor on a target nobody watches

**Category:** Future enhancement
**Source:** `2026-12-26-worktree-bazel-cache-cleanup` (`packages/tddy-worktree-service/src/bazel_cache.rs`)

Removing or clearing a worktree deletes its Bazel output base wherever the worktree was. The periodic part
— orphaned output bases, and the shared disk cache by age — runs in two places only: the daemon's own
account on its own host (`bazel_cache::collect_periodically`), and wherever somebody runs
`scripts/bazel-cache-gc.sh watch`. Two are left out:

- **another OS user's home on a supervised host** — the unprivileged daemon cannot read it;
- **a session target with no streak or orchestrator running** — it has no daemon.

There, a worktree removed by hand leaves its output base, and only Bazel's idle collection trims the disk
cache.

**Why deferred:** both need the daemon to choose accounts and targets to visit on a timer: which users have
sessions, which targets are reachable without waking a stopped Coder workspace or prompting for a key. The
removal path has none of these questions, because it already holds the shell.

**Done when:** the daemon runs `gc` through `OsUserShell` for each user with sessions, and on each target
of a live session, without starting a workspace or raising a prompt.
