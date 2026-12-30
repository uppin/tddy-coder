# 2026-12-30 — Notification values, the operator channel and the feed ports move to the api

**Type:** Refactor

- `session_notification` and `operator_channel` are in the `:api`, re-exported under the same paths.
- New ports: `AgentActivitySink`, `AgentActivity`, `ToolTurnPairs`, `ConversationFrameFeed`;
  `AgentActivityHub`, `ToolTurns` and `ConversationFrames` implement them.

`#flat-t4` 28 (#1593).
