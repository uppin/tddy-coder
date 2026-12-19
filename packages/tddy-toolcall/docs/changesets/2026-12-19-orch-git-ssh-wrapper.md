# 2026-12-19 — Local and orchestrated sessions settle SSH keys through `tddy-tools git-ssh`

**Type:** Bug Fix

`#orch-git-ssh` 1/2 ([#1243](https://github.com/uppin/tddy-coder/pull/1243)).

- `toolcall/ssh_key.rs`: `SshKeyResponse::Ready` carries `agent_socket: Option<String>` (serialized only when set); `SshKeyResponse::ready()` and `ready_with_agent(socket)`. Docs: [architecture.md](../architecture.md).

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-19-orch-git-ssh-wrapper.md).
