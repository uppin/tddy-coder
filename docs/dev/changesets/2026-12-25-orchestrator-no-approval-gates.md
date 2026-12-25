# 2026-12-25 — No operator approval gates; the orchestrator names operator waits and drives stacks to master

**Type:** Chore (workflow docs + prompt) · **Packages:** `tddy-agent-launch`

Operator request, 2026-12-25.

- **No approval gates.** `AGENTS.md` gains *Decisions — no operator approval gates*: no workflow stops to wait
  for the operator. Where a command or skill used to present something and wait (the streak map, a PRD, the
  step-6e acceptance-test review, a link or topology change, a merge plan, a drafted disagreement reply, a
  planned-scope deferral, the TODO gate, a claimed code issue, a snapshot `build-local`, a force-push over a
  reviewed PR), the agent decides — or its orchestrator decides for it — and records the decision in the PR
  description under `## Decisions`. The hard safety rules stay: no `--no-verify`, no secrets, no
  `#forcemerge`, never `gh stack unstack`, leased pushes only. The `.agents/` commands and skills
  (`plan-streak`, `yolo-streak`, `plan-red`, `green`, `green-yolo`, `fix-pr`, `pr-wrap`, `merge-pr-stack`,
  `pr-stack`, the planning template's `USER REVIEW` checkboxes, the offload drivers, `orchestrate-work`, …)
  point at that rule instead of waiting.
- **Orchestrator prompt** (`packages/tddy-agent-launch/src/project_home_prompt.md`): the operator is assumed
  to be only in the orchestrator's session, so every item that waits on them is named in the orchestrator's
  own replies — a closing **Waiting on you** list with what to do and where — and no child relies on the
  operator reading its view. A child's operator question is relayed and answered back, replacing the
  2026-12-02 "do not relay" rule. Its goal becomes each stack ready to merge to master in the shortest
  possible time, with any blocker on that path handled at P0. Landing needs no operator approval: the
  orchestrator lands a green, mergeable standalone PR with `#automerge` and a stack bottom-up with
  `gh stack merge`; a worker never merges.

Package record: [tddy-agent-launch](../../../packages/tddy-agent-launch/docs/changesets/2026-12-25-orchestrator-no-approval-gates.md).
Feature doc: [Project concept § Role prompt](../../ft/daemon/project-concept.md).
