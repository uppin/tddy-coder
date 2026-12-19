# 2026-12-19 — Apply the remote-git bound at startup (#deaf-peer 1/5, PR #1257)

- `tddy_core::set_git_network_timeout(config.git_network_timeout())` beside
  `set_git_ssh_command` in the Tauri setup: desktop-run remote git is bounded from boot.

Cross-package: [docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md](../../../../docs/dev/changesets/2026-12-19-deaf-peer-git-runner.md)
