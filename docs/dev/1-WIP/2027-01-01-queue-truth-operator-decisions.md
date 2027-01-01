# Changeset: Waiting on the operator — a question with options and a recommendation on the item, answered in the queue view, recorded and mirrored to the PR

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — proto change, web dialog, GitHub write (PR body), several packages
**Snapshot mode:** full
**Streak:** `#queue-truth` n9/12 — branch `feature/queue-truth/operator-decisions`
**Implementer sizing:** [G] Sonnet · xhigh · [W] Opus · medium

## Affected Packages

- `tddy-changeset-format`
- `tddy-work-queue`
- `tddy-tool-engine`
- `tddy-daemon-rpc`
- `tddy-tools`
- `tddy-service-interface`
- `tddy-workqueue-web`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-operator-decisions.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-operator-decisions.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-operator-decisions-initial-discovery.md`](2027-01-01-queue-truth-operator-decisions-initial-discovery.md)

## Summary

The owner asks with `work_item_ask_operator { item_id, question, options[{id,label,detail}], recommendation, rationale }`; the item shows *waiting on you* with the question in the queue view, which offers the options with the recommended one marked. The answer (`AnswerWorkItemQuestion`) records an `ItemDecision` on the item, clears the question, announces the answer to the owner as an attention `work_queue` activity, and appends it to the item's PR body under `## Decisions` as the project's account.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- No question/options/recommendation anywhere in the queue model.
- Decisions live only in PR bodies written by agents; the operator answers in the orchestrator's terminal.

**State B:**

- `WorkItem.operator_question: Option<OperatorQuestion>` and `WorkItem.decisions: Vec<ItemDecision>` (format).
- Tools: `work_item_ask_operator`, `work_item_withdraw_question` (owner); RPC `AnswerWorkItemQuestion` (operator, web).
- Signal `operator.waiting` (warning) via n1's door while a question is open; the answer publishes through the door.
- PR mirror: `## Decisions` section appended/created in the PR body (`GithubPrInsightApi::patch_pr_title_body`); a failed mirror is reported in the answer and retried on the next write, never silently lost.

## Scope

- [ ] Model + rules.
- [ ] Tools + RPC + proto.
- [ ] Activity via the door.
- [ ] PR mirror.
- [ ] View: waiting state + answer dialog.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-changeset/format/src/changeset/work_queue.rs` | edit — `OperatorQuestion`, `ItemDecision` | none |
| `packages/tddy-work-queue/rules/src/operator_decisions.rs` | new | none |
| `packages/tddy-work-queue/src/state_sync/decisions.rs` | new — ask/answer/mirror | none |
| `packages/tddy-work-queue/tests/operator_decisions_acceptance.rs` | new | none |
| `packages/tddy-tool-engine/src/work_item_decision_tools.rs` | new | none |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/decision_ops.rs, src/work_queue/decisions.rs` | new — handlers | none (new files) |
| `packages/tddy-daemon-rpc/src/exec_tool/{work_queue_tools.rs, project_home.rs}, src/work_queue/ports.rs` | edit — routing, RPC method | P126/P128 (row 5), P151 (row 6), P146 (late) |
| `packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs` | edit — the new tool name (after P383 #1711, tool definitions stay in `tddy-tool-engine/src/` and no `tddy-tools/src` edit is needed) | P383 #1711 (needs) |
| `packages/tddy-service-interface/proto/work_queue.proto` | edit — `AnswerWorkItemQuestion` | none |
| `packages/tddy-work-queue/api/rpc.rs` | edit — handler method with default | none |
| `packages/tddy-workqueue-web/src/{WorkItemOperatorQuestion.tsx (new), WorkItemRowCta.tsx, WorkItemStatusIcon.tsx, workQueue.ts}` | new/edit | none |
| `packages/tddy-workqueue-web/cypress/component/WorkItemOperatorDecisionAcceptance.cy.tsx` | new | none |

## Responsibility

- Owns the question/decision model, the ask/withdraw tools, the answer RPC, the PR mirror and the view's answer dialog.

## Boundaries

- Does not route a worker's question (workers ask the orchestrator; the orchestrator asks the operator).
- Does not notify Telegram (the existing operator channel sees the attention activity only if it already takes `work_queue` — unchanged).
- Does not edit the changeset files of the item's branch.

## Placement

**Streak:** `#queue-truth` — n9 of 12
**Unit:** stack `state-sync` — position 7 of 10 (n1 · n4 · n5 · n6 · n7 · n8 · **n9** · n10 · n11 · n12)
**Base:** `feature/queue-truth/usage-limit` (n8)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked above n1: the waiting signal and the answer's activity go through n1's door.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | door + activity | writes `operator.waiting`, publishes the answer | change the door |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `OperatorQuestion`, `QuestionOption`, `ItemDecision` and `WorkItem.{operator_question, decisions}` (format); `tddy_work_queue_rules::operator_decisions::{chosen_option, with_decision, AnswerRefusal, OPERATOR_WAITING_KEY, DECISIONS_HEADING}`; the `PrBodies` port and `AskOperator`, `AnswerOutcome`, `DecisionError`; `OperatorDecisions` (`ask`, `withdraw`, `answer`) — bodies `TODO(operator-decisions)`; the failing Rust tests. The tools, the daemon-rpc handlers, the `AnswerWorkItemQuestion` proto RPC and the web component with its spec are green's.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green
**Concurrent with:** n4, n5, n6, n7, n8, n10 (wave 2)
**Blocks:** none
**Flat-deps gate:** rows 1, 2, 5, 6 (and late P146 for `ports.rs`). Contracts proceed now.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`asking_the_operator_marks_the_item_waiting_with_the_question`** — `packages/tddy-work-queue/tests/operator_decisions_acceptance.rs`
  Question, options, recommendation stored; `operator.waiting` signal; activity.
- **`an_answer_records_the_decision_clears_the_question_and_wakes_the_owner`** — `packages/tddy-work-queue/tests/operator_decisions_acceptance.rs`
  `ItemDecision` appended; attention activity names the chosen option.
- **`the_decision_is_appended_to_the_prs_decisions_section`** — `packages/tddy-work-queue/tests/operator_decisions_acceptance.rs`
  Fake PR body with and without `## Decisions`: section created or appended, rest untouched.
- **`an_answer_naming_no_offered_option_is_refused`** — `packages/tddy-work-queue/tests/operator_decisions_acceptance.rs`
  Nothing written.
- **`a_failed_pr_mirror_is_reported_and_kept_for_retry`** — `packages/tddy-work-queue/tests/operator_decisions_acceptance.rs`
  GitHub fake fails: decision recorded, `mirrored: false` with reason; next write retries.
- **`the operator answers a waiting item from the queue view`** — `packages/tddy-workqueue-web/cypress/component/WorkItemOperatorDecisionAcceptance.cy.tsx`
  Recommended option marked; choosing sends `AnswerWorkItemQuestion`; row leaves waiting on the next snapshot.

## Green steps

1. Rebase onto n8's tip; n1 tests pass.
2. Model + rules.
3. Ops incl. PR mirror (markdown section edit as a pure function).
4. Tools, RPC, proto, handlers (after rows land).
5. View dialog + status shape.
6. Docs.
7. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
8. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **Ask and answer live beside the door (`src/state_sync/decisions.rs`), not in `item_ops/`.** They write the `operator.waiting` signal and announce through the async `QueueStateSync` door, and `item_ops` is the synchronous plan-operation layer.
- **The PR body is reached through a `PrBodies` port** the daemon fills from `GithubPrInsightApi` (`get_pr`, `patch_pr_title_body`), so the tests script a body that can fail.
- **Tools, handlers, proto and web are green's.** The routing edits sit under flat-deps rows P126/P128, P151 and P146, and the admission test waits on #1711. The contract pins the behaviour in `tddy-work-queue`.
- **No `tddy-tools/src/exec_tool_admission.rs` edit (flat-deps, 2027-01-01).** After P383 (#1711), `work_*` tool definitions stay in `tddy-tool-engine/src/`, and a new queue tool needs no edit in `tddy-tools/src`; only its name goes in `packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs`. This node needs #1711 (queue item n185).
- Answer mirrored to the PR body (project account), not as a comment — the repo's decisions live in `## Decisions`.
- Owner asks; workers route through the orchestrator.
- Risk: rows 1, 2, 5, 6, P146.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-operator-decisions-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] Decision recorded — acceptance tests self-reviewed against this changeset
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] Decision recorded — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`scripts/bazel-lint.sh //packages/{package}:all`, `scripts/bazel-lint.sh --fix-format`)
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
