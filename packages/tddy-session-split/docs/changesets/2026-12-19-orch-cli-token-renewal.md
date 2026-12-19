# 2026-12-19 — `SplitSessions` lends its token signer

**Type:** Feature

`#orch-git-ssh` 2/2 ([#1249](https://github.com/uppin/tddy-coder/pull/1249)).

- `split_ports.rs`: `SplitSessions::session_tokens_cloned() -> Option<SessionTokens>`, so
  `tddy-agent-launch` renews a local CLI session's token file through the host's signer.
- Docs: [module-layout.md](../module-layout.md).
