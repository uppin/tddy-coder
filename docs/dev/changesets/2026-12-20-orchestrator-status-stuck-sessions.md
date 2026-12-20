# 2026-12-20 — Orchestrator prompt: status updates end with the stuck sessions

**Type:** Docs/prompt · **Packages:** `tddy-agent-launch`

The orchestrator role prompt (`packages/tddy-agent-launch/src/project_home_prompt.md`) gains a rule under
"Keep the queue moving": every periodic status update to the operator ENDS with the sessions that are stuck
or waiting for the user, one line per session — display name, what it waits on (question or permission
dialog, acceptance-test review, idle prompt after a finished turn, stalled or failing run, unreachable
host, full disk) and since when. A session waiting on the operator's own answer says to answer it in that
session's own view (the existing "do not relay" rule). When none is stuck, the update ends with one line
saying so. `NotifyOperator` is unchanged: blockers while the operator is away.

**Tests:** `project_home_prompt_activity_guidance::the_prompt_ends_every_status_update_with_the_stuck_sessions`.
