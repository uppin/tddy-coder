# 2026-12-19 — Re-export `set_git_network_timeout` (#deaf-peer 1/5, PR #1257)

- `tddy_core::set_git_network_timeout` re-exported beside `set_git_ssh_command`, so daemon
  and desktop startup apply the remote-git bound the way they apply the ssh command.

Cross-package: [docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md](../../../../docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md)
