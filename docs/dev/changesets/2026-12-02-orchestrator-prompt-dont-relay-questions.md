# 2026-12-02 — Orchestrator prompt: don't relay a child's operator question

**Type:** Docs/prompt · **Packages:** `tddy-agent-launch`

The orchestrator role prompt (`packages/tddy-agent-launch/src/project_home_prompt.md`) now says that a
child's pending `AskUserQuestion` whose answer is the operator's decision is never copied into the
orchestrator's own prompt (no re-asking, no paraphrased options). The orchestrator tells the operator
briefly that session `<name>` is waiting and that they answer in that session's own view. It answers a
child's question itself only when the decision is already settled (operator instruction, plan, sensible
default). Motivation: a relayed planning question duplicated the child's and went stale once the operator
clarified in the child.
