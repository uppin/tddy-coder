# 2026-12-25 — The orchestrator names what waits on the operator and drives stacks to master fastest

The orchestrator's role prompt now assumes the operator is only in the orchestrator's session: every item
that waits on the operator is named in the orchestrator's own replies, in a closing **Waiting on you** list
(which session or PR, what to do, where, since when), and a child's operator question is put to the operator
there and answered back into the child, never left in the child's view. Children no longer wait on operator
approval gates; they decide and record each decision in the PR under `## Decisions`. The orchestrator's goal
is each stack ready to merge to master in the shortest possible time, with any blocker on that path handled
at P0, and it lands what is ready without operator approval (`#automerge` for a standalone PR,
`gh stack merge` bottom-up for a stack). See [Project concept § Role prompt](../project-concept.md).
