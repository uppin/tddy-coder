# 2026-12-09 — The askpass endpoint binds no listener; it is the prompt asker

**Type:** Feature

`#key-unlock` node 1 (PR #1187). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-agent-key-loader.md).

- `AskpassEndpoint` lost the loopback server, the URL, the grants, `register_clone`,
  `ask`/`ask_reporting_rejection` and the prompt-text classification; it raises, waits and
  decrypts (`answer_of`), and `ask_operator` is the fixed-lifetime direct ask.
- `impl tddy_ssh_key::OperatorPassphrase for AskpassEndpoint` raises the prompt through
  `HostPromptRegistry::issue_with(PromptIssue)` with the request's wait as the prompt's lifetime
  and the context carried to the registry, which stores it nowhere in this change.
- `CloneGrants`, `CloneGrant`, the HTTP route (`http.rs`) and the askpass proto wire are
  deleted; `tests/clone_grants.rs` with them. The kept tests re-drive the secret-leak pin through
  the direct ask.
