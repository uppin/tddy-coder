# 2026-12-19 — `git.network_timeout_secs` bounds remote git (#deaf-peer 1/5, PR #1257)

- `GitConfig::network_timeout_secs` (`u64`, default 300) + `network_timeout()` (clamped to at
  least 1 s), covered by `git_network_timeout_config_unit`.

Cross-package: [docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md](../../../../docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md)
