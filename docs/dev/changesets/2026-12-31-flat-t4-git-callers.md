# 2026-12-31 — The callers of git take it from the session host

**Type:** Refactor (#1651, `#flat-t4` 43)

- `tddy-git/contract`, offered by `:api`, holds `UserShellGit`, `TargetCheckouts` and `HostGit` (with `GitPlumbing`).
  `GitCli` implements them; each method calls the function that was called before.
- The daemon installs `GitCli` once, with `DaemonSessionHost::with_host_git`. A host given no git refuses what needs it:
  `FAILED_PRECONDITION`, "this session host was given no git operations".
- `tddy-session-split`, `tddy-agent-launch` and `tddy-daemon-rpc` name `tddy-git/api` only, tests included.
- Allowlist rows P16, P134 and P324 are cut.
- `tddy-git/testing` gains `RepoGit`, which runs `git` against a suite's repository. Tests-only wiring parts use `GitCli`,
  selected by the `real-git` feature where a support module is shared with a deep suite.
- The suites whose subject is the cut, the home worktree or a target checkout are in
  `tddy-session-lifecycle/whole/worktree-tests`; the `_via_shell` command suites are in wiring parts.
