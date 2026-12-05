# 2026-12-05 — Orchestrator prompt: a start is not done until the agent is working

**Type:** Docs/prompt · **Packages:** `tddy-agent-launch`

The orchestrator role prompt (`packages/tddy-agent-launch/src/project_home_prompt.md`) makes the
start half of the acknowledgement rule a hard rule. A start that reads `succeeded` does not prove
the agent began: a Muse session sat on its "Do you trust this workspace?" dialog after its
start succeeded, and the orchestrator reported it as started. After every start that reads
`succeeded`, and after every resume, the orchestrator MUST confirm the agent passed its startup
gates and began the task — by waiting (`WaitSessionWatchEvents`) for its first activity (a
back-channel message, a tool-call `activity` event, or `became_active`) or by reading its TUI
(`ReadSessionTerminal`) and seeing it working — before reporting it started or counting its slot
as filled. A trust, permission or login dialog, a model picker, or an idle empty prompt means it
has not started: the gate is cleared (`ClaimSessionTerminal` → `SendSessionKeys` →
`ReleaseSessionTerminal`) and checked again. The Cursor steering half of the bullet is unchanged.
