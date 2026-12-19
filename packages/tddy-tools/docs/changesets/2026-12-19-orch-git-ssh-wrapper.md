# 2026-12-19 — Local and orchestrated sessions settle SSH keys through `tddy-tools git-ssh`

**Type:** Bug Fix

`#orch-git-ssh` 1/2 ([#1243](https://github.com/uppin/tddy-coder/pull/1243)).

- `git_ssh.rs`: the `Ready` answer's `agent_socket`, when non-empty, is exported as `SSH_AUTH_SOCK` to the `ssh` that `exec_ssh` runs; absent, the environment is untouched. Docs: [README](../../README.md).

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-19-orch-git-ssh-wrapper.md).
