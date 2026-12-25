# 2026-12-25 — Orchestrator prompt: operator waits in its own replies, stacks to master fastest

**Type:** Docs/prompt

- **Prompt** (`src/project_home_prompt.md`) — new *Your goal* (each stack ready to merge to master in the
  shortest possible time; blockers on that path are P0) and *The operator* (the operator is only in this
  session; no approval gates — children decide and record `## Decisions` in the PR; a closing **Waiting on
  you** list names every operator item with what to do and where). *Answer a session's question* now
  answers itself or relays the question to the operator and answers back, replacing the "do not relay" rule;
  the status-update rule ends with blockers, then **Waiting on you**. *Keep the queue moving* gains
  *Blockers first* and *Land what is ready* (no operator approval: `#automerge` for a standalone PR,
  `gh stack merge` bottom-up for a stack).
- **Tests** (`tests/project_home_prompt_activity_guidance.rs`) — the "do not relay" pin is replaced by pins
  for the operator-only-here assumption, the **Waiting on you** list, no approval gates, and the goal.

Cross-package record: [docs/dev/changesets](../../../../docs/dev/changesets/2026-12-25-orchestrator-no-approval-gates.md).
