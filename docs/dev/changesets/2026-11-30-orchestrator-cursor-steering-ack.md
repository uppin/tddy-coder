# 2026-11-30 — Orchestrator prompt: acknowledge Cursor steers

**Type:** Docs/prompt · **Packages:** `tddy-agent-launch`

The orchestrator role prompt (`packages/tddy-agent-launch/src/project_home_prompt.md`) extends the
"Check every start and steer is acknowledged" rule for Cursor (`cursor-cli`) sessions. Cursor puts a
message typed into a running session into its follow-ups queue, which the agent does not read while a
command runs, so `SendSessionMessage` reports `echo_seen` while the steer sits unread. After steering
a Cursor session the orchestrator claims its terminal, presses Enter (twice if needed) to send the
follow-up as a steer, confirms on screen that the message left the follow-ups box and the agent acts
on it, and releases the terminal.
