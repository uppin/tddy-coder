# 2026-12-30 — The daemon's RPC families are handed their git

**Type:** Refactor

PR #1611 (`#flat-t4` 39) cuts the allowlist row `P462` (`tddy-daemon-rpc` -> `tddy-git-exec`). The
handlers call the contract's `GitResolver`, which they get from `DaemonSessionHost::git()` or, for
code navigation, from `tddy-daemon`. `tddy-workspace-bins` gains `git_stub::git_resolver()` for tests.

## Decisions

- `P528` (`tddy-session-lifecycle` -> `tddy-git-exec`) stands. The host would have to be given a
  resolver at construction, which 149 `DaemonSessionHost::new` calls and about 180 `test_util` calls
  would feed. A `with_git` that refuses until it is called was rejected: best-effort reads turn the
  refusal into an empty answer, so a suite that forgot it could pass on nothing. It is follow-up node
  n39b, best after `test_util` moves to a test-support part.
- A resolver is injected, not a resolved program: a bad `TDDY_GIT_BIN` is still refused where git is
  wanted, not at the daemon's start.

Durable reference: [`architecture.md`](../../../packages/tddy-daemon-rpc/docs/architecture.md).
