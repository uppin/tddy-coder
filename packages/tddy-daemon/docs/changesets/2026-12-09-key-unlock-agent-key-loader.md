# 2026-12-09 — The daemon binds no askpass listener

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

The runtime's `bind_askpass` is the synchronous `askpass_prompt_asker`: it builds the prompt
asker over the host prompts and the host keypair. There is no loopback route to bind. The
configuration templates document `ssh_keys.agent_lifetime_seconds`, and the supervisor
production template and `./install` put `ssh-add`, `ssh-keygen` and `tddy-askpass` under
`exec_roots`.
