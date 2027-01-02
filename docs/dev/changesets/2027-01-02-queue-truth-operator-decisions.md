# 2027-01-02 — Waiting on the operator: a question with options, answered in the queue view

**Type:** Feature

**Packages:** `tddy-changeset-format`, `tddy-work-queue` (+ `api`, `rules`), `tddy-tool-engine`, `tddy-daemon-rpc`,
`tddy-daemon` (wiring), `tddy-service-interface`, `tddy-workqueue-web`, `tddy-agent-launch`, `tddy-tools` (admission test)

- `tddy-changeset-format`: `WorkItem.operator_question` (`OperatorQuestion`, `QuestionOption`) and
  `WorkItem.decisions` (`ItemDecision`, with `mirrored` / `mirror_error`).
- `tddy-work-queue-rules`: `operator_decisions` — `chosen_option` (an answer must name an option the question
  offered) and `with_decision` (the decision appended under the PR body's `## Decisions`, the section created at the
  end when there is none, every other line kept, a decision already in the body never written twice).
- `tddy-work-queue`: `OperatorDecisions` (`ask`, `withdraw`, `answer`) beside the state door. Asking writes the
  question on the item and the `operator.waiting` signal (warning) through the door; answering records the
  `ItemDecision`, clears the question and the waiting signal and sets `operator.answer` (warning, so the owner is
  woken), then mirrors every unmirrored decision into the item's PR body through the `PrBodies` port — a failed
  write is reported in the outcome, kept on the decision (`mirrored: false`, the reason) and retried by the next
  ask or answer. `HostOperatorDecisions` implements the api port `QueueOperatorDecisions` over `QueueDoors`.
- `tddy-tool-engine`: the owner tools `work_item_ask_operator` and `work_item_withdraw_question`
  (`work_item_decision_tools`), after `work_item_open_pr` in the catalogue.
- `tddy-daemon-rpc`: the tools' handler `work_queue_tools/decision_ops.rs` (on the async path, with a lazily built
  project-account `PrBodies`) and the RPC `AnswerWorkItemQuestion` (`work_queue/decisions.rs`, answering the queue
  json, `mirrored` and `mirror_error`); `RpcHandlers::attach_operator_decisions` late-binds the port for both.
- `tddy-daemon`: `QueueSyncHost` is the `QueueDoors`; `mount` attaches `HostOperatorDecisions`. Wiring only.
- `tddy-service-interface`, `tddy-client-web`: the proto RPC and its regenerated TypeScript.
- `tddy-workqueue-web`: `WorkItemOperatorQuestion` on the row — the question, the rationale and one button per
  option, the recommended one marked; the answer goes through `WorkItemLinks.onAnswerQuestion`.
- `tddy-agent-launch`: the orchestrator prompt names the two tools.
- Flat-deps rows P126/P128 (#1718), P151 and P146 had not landed: the handlers, the RPC and the routing go through
  today's files, as `#queue-truth` 3/12 did, and add no dependency edge (the port impl lives in `tddy-work-queue`).
- Verified on CI only (the host was near its disk floor, so no local Bazel build or test ran).
