# 2026-11-30 — The kernel carries a tool call's notice

**Type:** Feature

`SessionNotification` gains `activity: Option<ActivityItemNotice>`: the tool call that ended, for an
`AgentToolCall` notification published while a watch asks for `activity` on its session; `None` for
every other source, and for the tool-call notifications a session raises for its drawer alone.
Server-side only — the wire event the drawer reads carries nothing new.
