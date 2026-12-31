# 2026-12-31 — Git as another user and a target checkout are ports

**Type:** Refactor

- `contract/` holds `UserShellGit`, `TargetCheckouts` and `HostGit`, and the values of a target checkout.
  `GitCli` implements them over the same functions.
- `testing/` holds `RepoGit`, and `NoGitPlumbing` is a `HostGit` too.

Node n43 of `#flat-t4` (#1651).
