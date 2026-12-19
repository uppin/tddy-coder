# 2026-12-19 — Local and orchestrated sessions settle SSH keys through `tddy-tools git-ssh`

**Type:** Bug Fix

`#orch-git-ssh` 1/2 ([#1243](https://github.com/uppin/tddy-coder/pull/1243)).

- `proto/activity.proto`: `SettleOwnSshKeyResponse` gains `string agent_socket = 3;` (empty when no daemon-host agent was used); regenerated `tddy-client-web` and `tddy-rust-typescript-tests` TypeScript.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-19-orch-git-ssh-wrapper.md).
