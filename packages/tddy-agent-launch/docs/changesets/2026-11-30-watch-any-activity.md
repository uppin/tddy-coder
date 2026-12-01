# 2026-11-30 — The orchestrator role prompt follows a child's tool calls

**Type:** Feature

`project_home_prompt.md` names the `activity` watch kind and its four filters (`tool_names`,
`statuses`, `text`, `paths`), tells the orchestrator an activity event is one per tool call, when
it ends, cut at 4 KiB, recorded only while a watch asks and never waking, and gives the example for
a child that cannot message: have it print a `REPORT:` line and wait with `activity` filtered
`text: "^REPORT:"`.
