# 2026-12-10 — The composition root builds the daemon git's key gate once and hands it to the worktree service, the session host and the queue fetch

**Type:** Feature
**PR:** [#1193](https://github.com/uppin/tddy-coder/pull/1193) (`#key-unlock` 5/7)

Wiring only. `runtime/mount_host/git_key_gate.rs` builds, once at mount, the askpass endpoint a
key's passphrase is answered through and beside it the daemon-run git's key gate —
`tddy-daemon-rpc`'s `SettlingGitKeyGate` over this daemon's spawn backend, asking through that
endpoint, the agent socket resolved the way the session handler resolves it
(`WellKnownAgentSockets`), the key loaded for the configured `ssh_keys.agent_lifetime_seconds`
lifetime at the daemon-host site. Both ride `Served`: the worktree service is built with the gate
(`with_git_key_gate`), the session host installs it (`with_git_key_gate`), and the queue fetch
reaches it through the exec-tool host. This added `tddy-ssh-key` to the crate's dependencies — the
wiring the changeset's owned surface already names.
