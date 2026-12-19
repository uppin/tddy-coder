# 2026-12-19 — Local and orchestrated sessions settle SSH keys through `tddy-tools git-ssh`

**Type:** Bug Fix

`#orch-git-ssh` 1/2 ([#1243](https://github.com/uppin/tddy-coder/pull/1243)).

- `service/own_session_ssh_key.rs`: `settle_own_ssh_key_impl` no longer requires `Capability::OperatorNotify` (the hook token authenticates any CLI session) and answers the settled `agent_socket`. Docs: [activity-service.md](../activity-service.md).

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-19-orch-git-ssh-wrapper.md).
