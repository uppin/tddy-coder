# 2026-12-30 — Conversation worktrees and session mirrors behind apis

**Type:** Refactor

`#flat-t4` 49 cuts the allowlist rows `P32`, `P269`, `P270` and `P310`: `tddy-agent-launch`,
`tddy-session-agents` and `tddy-session-lifecycle` no longer depend on `tddy-subagent-worktree`, and
`tddy-session-agents` no longer depends on `tddy-session-sync`.

- `packages/tddy-subagent-worktree/api` holds the conversation values and the ports
  `ConversationCheckout`, `SessionConversations`, `ConversationCall` and `ConversationWorktreeSource`.
  `GitConversationWorktrees` implements them.
- `packages/tddy-session-sync/api` holds the mirror values and the ports `SessionMirror` and
  `SessionMirrors`. `GitSessionMirrors` implements them.
- `tddy-daemon` installs both on the session host. A host without one refuses the operation that
  needs it.
- Suites that need a real implementation live in `whole/` wiring parts.

## Decisions

- The host's tool route holds a call object, so the commit goes through the worktree handle the call
  started on.
- The source takes git and the filesystem per call, so each call site resolves git when it needs it.
- The ports are `Option` on the host with an explicit refusal and no default implementation.
