# Changeset: A session reports status, notes and badges to its own item — across hosts, retried or failing loudly

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — several packages (tool-engine access rule, tddy-tools CLI, work-queue), cross-host through n4
**Snapshot mode:** full
**Streak:** `#queue-truth` n11/12 — branch `feature/queue-truth/session-reports`
**Implementer sizing:** [G] Sonnet · high · [W] Opus · low

## Affected Packages

- `tddy-tool-engine`
- `tddy-work-queue`
- `tddy-daemon-rpc`
- `tddy-tools`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-session-reports.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-session-reports.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-session-reports-initial-discovery.md`](2027-01-01-queue-truth-session-reports-initial-discovery.md)

## Summary

A worker session writes its progress to **its own** item instead of sending messages: `work_item_report { status?, note?, badges? }` (and `tddy-tools report`) — offered to a session the item addresses, for that item only. The write becomes `report.*` signals and a change-log note through n1's door, reaches a queue on another host through n4's route, and the call returns only when the queue's host has the write or exits non-zero naming why.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- A linked child session cannot write to its own item. Evidence, 2027-01-01, this planner (linked to item `n168` of queue `01a29ab0-…`): `PERMISSION_DENIED: tool work_queue_list is not offered to a session that is only addressed by a work queue: it may read a queue's status and its pull requests only`.
- Workers report with `tddy-tools send` (success = written to the sender's local log, delivered only through the relay).
- Addressed access = reads only (`tddy-tool-engine/src/work_queue_access.rs`, `caller_records.rs:371-406`).

**State B:**

- Access `OwnItem`: an addressed session may call `work_item_report` on the item that addresses it, nothing else.
- `report.status` (text), `report.badge.<key>` (toned) signals; notes append to the change log.
- Remote: through n4's route; the tool answers after the queue host's ack, or fails with the route's reason after the retry window.
- `tddy-tools report --status … --note … --badge key=text:tone`.

## Scope

- [ ] Access rule.
- [ ] Tool + handler.
- [ ] CLI.
- [ ] Agent docs: briefs report to the item; `tddy-tools send` stays for conversation.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-tool-engine/src/work_queue_access.rs` | edit — `may_report_to` | none |
| `packages/tddy-work-queue/src/state_sync/route.rs` | edit — `apply_confirmed` (cross-host-sync's file) | none |
| `packages/tddy-tool-engine/src/work_item_report_tools.rs` | new | none |
| `packages/tddy-work-queue/src/state_sync/report.rs` | new — report → signal writes | none |
| `packages/tddy-work-queue/tests/session_reports_acceptance.rs` | new | none |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/report_ops.rs` | new | none (new file) |
| `packages/tddy-daemon-rpc/src/exec_tool/{work_queue_tools.rs, project_home.rs}, work_queue_tools/caller_records.rs (tool-engine)` | edit — routing, offered set | P126/P128 (row 5), P151 (row 6) |
| `packages/tddy-tools/src/{report_cli.rs (new), cli dispatch}` | new/edit — the `tddy-tools report` command | P373/P380 (row 2), P374 (row 3) if `server.rs` |
| `packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs` | edit — the new tool name (after P383 #1711, tool definitions stay in `tddy-tool-engine/src/` and no `tddy-tools/src` edit is needed) | P383 #1711 (needs) |
| `.agents/skills/orchestrate-work/SKILL.md, .agents/commands/{yolo-streak,green-yolo}.md` | edit — report to the item | none |

## Responsibility

- Owns `OwnItem` access, `work_item_report`, `report.*` keys, `tddy-tools report`.

## Boundaries

- Does not give addressed sessions any other write.
- Does not change `tddy-tools send` or the relay.
- Does not implement the cross-host route (n4).

## Placement

**Streak:** `#queue-truth` — n11 of 12
**Unit:** stack `state-sync` — position 9 of 10 (n1 · n4 · n5 · n6 · n7 · n8 · n9 · n10 · **n11** · n12)
**Base:** `feature/queue-truth/worktree-link` (n10)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** stacked above n4 and n5: its remote-report tests exercise n4's daemon route and n5's target path; writes through n1's door.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `state-sync` | door, signals | writes `report.*` | change the door |
| n4 `cross-host-sync` | `QueueHostRoute`, outbox, ack | reports from a session held by another daemon; the tool waits for the ack | change retry or the proto |
| n5 `target-sync` | the target state file format and its reconciler | `tddy-tools report` on a Coder target rewrites the state file | change the format or the reader |

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_work_queue_rules::item_reports::{ItemReport, ReportBadge, ReportRefusal, report_writes, REPORT_*}`; `SessionReports::report` and `RoutedStateSync::apply_confirmed`; `tddy_tool_engine::work_item_report_tools::{WORK_ITEM_REPORT, work_item_report_tool_def}` (not yet offered) and `work_queue_access::may_report_to` — bodies `TODO(session-reports)`; the failing Rust tests. The `tddy-tools report` command with its acceptance test, the daemon-rpc handler and the skill edits are green's.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n1, n4 and n5 are green
**Concurrent with:** n12
**Blocks:** none
**Flat-deps gate:** rows 1, 2, 3 (tddy-tools), 5, 6 (daemon-rpc). Contracts proceed now.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`a_linked_session_reports_status_to_its_own_item`** — `packages/tddy-work-queue/tests/session_reports_acceptance.rs`
  `report.status` set; change log note; activity to owner.
- **`a_session_cannot_report_to_an_item_that_does_not_address_it`** — `packages/tddy-tool-engine/tests/work_queue_access_unit.rs`
  Other item → refused.
- **`a_report_from_another_host_returns_after_the_queue_host_has_it`** — `packages/tddy-work-queue/tests/session_reports_acceptance.rs`
  Two-host route: ack before answer.
- **`a_report_the_queue_host_cannot_take_fails_naming_the_reason`** — `packages/tddy-work-queue/tests/session_reports_acceptance.rs`
  Route down past the window → error with host and reason (the outbox still holds it).
- **`tddy_tools_report_exits_non_zero_when_the_report_is_not_delivered`** — `packages/tddy-tools/tests/report_cli_acceptance.rs`
  CLI against a refusing daemon double.

## Green steps

1. Rebase onto n10's tip; n1 and n4 tests pass.
2. Access rule + tool def.
3. Report writes + handler (after rows 5, 6).
4. CLI (after rows 1–3).
5. Agent docs.
6. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
7. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **No new `WorkQueueAccess` variant. An addressed session is offered `work_item_report`, and `may_report_to` limits it to its own item.** A variant would widen the exhaustive match in `work_queue_tools.rs` and change what every addressed session is offered. The check stays one pure function, made where the queue is held.
- **A report answers at once when the queue's host can't take it. It doesn't wait out the 2-minute window.** A tool call blocked for two minutes stalls the agent. The error names the host and the route's reason, and the batch stays in the outbox for the next delivery pass, so nothing is lost.
- **`apply_confirmed` is added to cross-host-sync's `RoutedStateSync`.** The method is additive, and a report needs delivery confirmed before the call answers. `apply` stays fire-and-keep.
- **A note is the `report.note` signal.** Each note's write is a change-log entry through the door, which is how the log keeps notes, and the latest shows on the item.
- **No `tddy-tools/src/exec_tool_admission.rs` edit (flat-deps, 2027-01-01).** After P383 (#1711), `work_*` tool definitions stay in `tddy-tool-engine/src/`, and a new queue tool needs no edit in `tddy-tools/src`; only its name goes in `packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs`. This node needs #1711 (queue item n185).
- Narrow write for addressed sessions (own item, report keys only) rather than owner-equivalent access.
- The call waits for the ack (loud) — a report that returns success is on the queue's host.
- Risk: rows 1, 2, 3, 5, 6.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-session-reports-initial-discovery.md`)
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
