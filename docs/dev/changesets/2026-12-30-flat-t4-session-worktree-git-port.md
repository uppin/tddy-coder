# 2026-12-30 — sessions' worktrees reach git through the `GitPlumbing` port

**Type:** Refactor

PR #1582 (`#flat-t4` 17) cuts the allowlist row `P341` (`tddy-session-worktree` → `tddy-git`) without
a behaviour change to the git operations.

- `GitPlumbing` covers the fetch, resolve, push, worktree and branch operations
  `tddy-session-worktree` calls; `GitCli` implements it over the same free functions. The pure
  ref-name and worktree-path rules are free functions of `tddy-git/api`.
- `pub use tddy_git::*` is gone from `tddy-session-worktree`, and with it the `tddy_core::` paths of
  the git items. Callers name `tddy-git`. The unused deprecated alias
  `DOCUMENTED_DEFAULT_INTEGRATION_BASE_REF` is deleted.
- `tddy-git/contract` holds the trait and its values; `tddy-git/testing` holds `NoGitPlumbing`.
  `tddy-coder` takes git from its binaries as `RunGit { program, plumbing }`.
- `resolve_chain_base_ref` and its off-worker form take a `SpawnedBranch`; the chain bootstrap and
  Telegram's chain-base merge take a `ChainParent`.
- `LaunchSessionFiles::context_docs` takes the plumbing from its caller, `tddy-agent-launch`.
- Suites that run real git are wiring parts of `tddy-session-worktree`, `tddy-projects`,
  `tddy-telegram-control` and `tddy-workflow-recipes`.
- Fixed on the way: a session whose tmux client ended while its agent lived was listed unreachable
  until the detach watcher's first probe. The watcher now starts it live when the probe that
  classified the ending found the agent alive.

## Decisions

- One git port for the repository: `GitPlumbing` is extended rather than joined by a second port.
- The trait lives in a contract because `tddy-git/testing`, a library for tests, may name only
  libraries and contracts. `tddy-git/api` re-exporting it is the interface of `tddy-git` offering its
  own contract part (as `tddy-task/api` and `tddy-sandbox/api` do), not a compatibility path: the
  port is still `tddy-git`'s and no item is reachable through a crate that does not own it.
- `ChainParent` is reachable as `tddy_core::ChainParent` through the facade's existing whole-crate
  re-export, as the functions that take it are. No `pub use` is added to `tddy-core`.
- Files already over 500 production lines grew by the port's parameters; see
  [the todo entry](../todo/2026-12-30-flat-t4-git-port-grew-oversized-files.md).

Durable reference: [`tddy-git` architecture](../../../packages/tddy-git/docs/architecture.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
