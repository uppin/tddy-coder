# 2026-11-30 — Orchestrator prompt: poll silent sessions

**Type:** Docs/prompt · **Packages:** `tddy-agent-launch`

The orchestrator role prompt (`packages/tddy-agent-launch/src/project_home_prompt.md`) gains a
"Poll silent sessions" rule. A child whose first report never arrives, or whose host lacks the back
channel (old `tddy-tools` without `--host`, a host out of the common room), is marked silent and
checked about every 15 minutes through `ReadSessionTerminal` and `ReadSessionActivity` (report
lines, errors, finished turn, low disk), using a recurring check or timed wait, never a tight loop.
Waits must include `turn_finished`, `waiting_for_input` and `ended`, which the host daemon raises
even when the agent cannot message. An unreachable host is reported and retried at the next check;
the session is never dropped.

It also gains a naming rule: work items, PR titles and PR descriptions carry no internal queue
numbers (refer to other work by PR number or title); a session's display name is a short version
of its task; and a session working on a single PR takes a unique, recognisable name derived from
that PR's description.
