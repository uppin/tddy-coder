# Changeset: Merging through the queue takes a merge method — squash by default — for direct merges, landings and armed merges

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 4 — four packages (github, work-queue, daemon-rpc, tool-engine) plus the proto; every merge path (direct, land, armed schedule) changes
**Snapshot mode:** full
**Streak:** `#queue-truth` n2/12 — branch `feature/queue-truth/merge-method`
**Implementer sizing:** [G] Sonnet · high · [W] Opus · low

## Affected Packages

- `tddy-github`
- `tddy-work-queue` (+ `rules`, `api`)
- `tddy-changeset-format`
- `tddy-daemon-rpc`
- `tddy-tool-engine`
- `tddy-service-interface`
- `tddy-workqueue-web`

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-merge-method.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-merge-method.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-merge-method-initial-discovery.md`](2027-01-01-queue-truth-merge-method-initial-discovery.md)

## Summary

`work_item_merge`, `work_queue_land` and a firing merge schedule all call `GithubPrApi::merge_pr(number)`, which hard-codes `{"merge_method":"merge"}` (`tddy-github/src/pr_api.rs:644`) — so on 2027-01-01 the queue made a merge commit where squash was wanted. This node threads a `MergeMethod { Squash, Merge, Rebase }` from the tool/RPC through `QueueGithub::merge` to the REST call, defaults it to `squash`, stores it on an armed merge schedule, and moves the agent docs so workers arm a queue merge instead of running their own `gh pr merge --auto` watchers.

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- `QueueGithub::merge(number) -> sha` (`tddy-work-queue/api/landing.rs:40-44`) has no method; `DaemonQueueWorld` calls `gh.merge_pr(number)` (`daemon-rpc/.../git_work/queue_ports.rs:300-305`).
- `GithubPrApi::merge_pr(number)` (`tddy-github/api/pr_api.rs:98`) has 36 implementations across 18 files (real + fakes).
- `Schedule.kind = Merge { skip_review }` stores no method; `work_item_schedule`, `work_queue_schedule_wave`, `work_queue_land` take none.
- Workers merge themselves: `green-yolo.md:351` (`gh pr merge --auto --squash --match-head-commit`), `orchestrate-work/SKILL.md:306`, `yolo-streak.md:753`.

**State B:**

- `MergeMethod` in `tddy-github/api` and `GithubPrApi::merge_pr_with(number, method)` (real implementation sends it; a default body refuses with `unsupported merge method` so the 35 fakes need no change); `merge_pr` stays, documented as the merge-commit call.
- `QueueGithub::merge(number, method)`; `engine::land` and `merge_item` carry it.
- `work_item_merge`, `work_queue_land` and `work_item_schedule`/`work_queue_schedule_wave` take `merge_method` (`squash` when omitted); `ScheduleKind::Merge { skip_review, merge_method }` (serde default `squash`, so armed schedules written before keep squashing).
- A registered-stack member is refused with a named reason (GitHub refuses REST merges of stack members) instead of failing opaquely.
- Agent docs: workers no longer run merge watchers; the orchestrator arms `work_item_schedule { kind: merge, merge_method: squash }`.

## Scope

- [ ] **GitHub**: `MergeMethod`, `merge_pr_with`, the REST body per method.
- [ ] **Queue**: method through `QueueGithub`, `engine::land`, `merge_item`, schedules (stored, shown in `work_queue_schedules`).
- [ ] **Tools and RPCs**: `merge_method` on `work_item_merge`, `work_queue_land`, `work_item_schedule`, `work_queue_schedule_wave`; proto fields on `ScheduleWorkItemRequest`, `ScheduleWorkQueueWaveRequest`, `LandWorkQueueRequest`.
- [ ] **Stack members**: refused with the reason.
- [ ] **Agent docs**: `green-yolo.md`, `orchestrate-work/SKILL.md`, `yolo-streak.md`, `merge-pr-stack.md` point at armed queue merges.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-github/api/pr_api.rs` | edit — `MergeMethod`, `merge_pr_with` | none |
| `packages/tddy-github/src/pr_api.rs` | edit — REST body per method (`:637-644`) | none |
| `packages/tddy-work-queue/api/landing.rs` | edit — `QueueGithub::merge(number, method)` | none |
| `packages/tddy-work-queue/src/engine.rs, src/port.rs` | edit — carry the method | none |
| `packages/tddy-work-queue/rules/src/schedule.rs` | edit — method on an armed merge | none |
| `packages/tddy-work-queue/tests/common/mod.rs (+ tests using `QueueGithub`)` | edit — fakes record the method | none |
| `packages/tddy-changeset/format/src/changeset/work_queue.rs` | edit — `ScheduleKind::Merge.merge_method` | none |
| `packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work/queue_ports.rs` | edit | P126/P128 (row 5), P151 (row 6), P138/P295 (row 8), P146 (late) — whichever names this file |
| `packages/tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work/{land_ops,node_ops}.rs, work_item_git_tools.rs` | edit — parse and pass the method | P126/P128, P151 |
| `packages/tddy-daemon-rpc/src/work_queue/{land.rs, schedules/rpc.rs}` | edit | P126/P128, P138/P295, P146 (late) |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/queue_legs.rs` | edit — schedule args | P126/P128, P151 |
| `packages/tddy-tool-engine/src/{work_item_git_tools.rs, work_queue_schedule_tools.rs, work_queue_land_tools.rs}` | edit — schemas | none (tool-engine is a row target, not a source) |
| `packages/tddy-service-interface/proto/work_queue.proto` | edit — `merge_method` fields | none |
| `packages/tddy-workqueue-web/src/{SchedulesPanel.tsx, LandAndPropagate.tsx}` | edit — method shown (and chosen) when arming / landing | none |
| `packages/tddy-daemon-rpc/tests/work_queue_land_rpc_acceptance.rs, work_queue_schedules_rpc_acceptance.rs` | edit — new cases | P126/P128 (verify) |
| `.agents/commands/{green-yolo,yolo-streak,merge-pr-stack}.md, .agents/skills/orchestrate-work/SKILL.md` | edit — armed queue merges replace worker watchers | none |

## Responsibility

- Owns `MergeMethod` and `GithubPrApi::merge_pr_with`.
- Owns the `method` parameter on `QueueGithub::merge` and on every queue merge path (direct, land, armed).
- Owns `merge_method` on the merge tools, the schedule tools and their RPCs, with `squash` as the default.
- Owns the stack-member refusal and the agent-doc change from worker merge watchers to armed queue merges.

## Boundaries

- Does not land a registered stack through the queue (`gh stack merge`'s asynchronous API) — refused with a reason; a future enhancement.
- Does not add signals or activities (n1's surface) and does not depend on n1.
- Does not change `work_item_repoint`/propagate or the schedule conditions.

## Placement

**Streak:** `#queue-truth` — n2 of 12
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak and no node depends on it; the incident it fixes should not wait on the foundation stack.

## Dependencies

None in the streak: this PR consumes no other node's surface or behaviour.

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_changeset_format::changeset::{MergeMethod, Schedule.merge_method}` (serde-additive; `None` squashes); `tddy_work_queue_rules::schedule::{arm_merge, merge_method_of}`; `GithubPrApi::merge_pr_with(number, &str)` (default body refuses) and `tddy_github::pr_api::merge_request_body`; `QueueGithub::merge_with(number, MergeMethod)` (default body refuses) and `tddy_work_queue::engine::land_with` — every body `// TODO(merge-method): implement`.
- The wire surface — `merge_method` in the tool schemas, the proto fields, the daemon tools' parsing and the `QueueGithub` implementor in `queue_ports.rs` — is green's, after flat-deps rows 5/6/8 land (see Decisions).
- The failing tests below.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — the tests drive the engine with a recording `QueueGithub` fake and the daemon tools through the existing harness
**Concurrent with:** n1 `state-sync`, n3 `open-pr` (wave 1)
**Blocks:** none
**Flat-deps gate:** P126/P128 (row 5) and P151 (row 6) touch `work_item_git_tools/**` and `work_queue/land.rs`; P146 (late) touches 20 work-queue files — the orchestrator sets `needs` on the row PRs that name this footprint's daemon-rpc files. Contracts proceed now.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`a_merged_item_is_squashed_when_no_method_is_named`** — `packages/tddy-work-queue/tests/land_propagate_engine_acceptance.rs`
  `land` merges through `QueueGithub::merge_with(n, Squash)`.
- **`a_landing_uses_the_method_it_was_given`** — `packages/tddy-work-queue/tests/land_propagate_engine_acceptance.rs`
  `land_with` passes `Merge`, `Rebase` and `Squash` to the port unchanged, per item.
- **`an_armed_merge_keeps_its_method_until_it_fires`** — `packages/tddy-work-queue/rules/tests/schedule_unit.rs`
  `arm_merge` stores the method; `merge_method_of` answers it.
- **`a_merge_armed_before_methods_were_recorded_squashes`** — `packages/tddy-work-queue/rules/tests/schedule_unit.rs`
  A schedule JSON without `merge_method` reads back `None` and merges by squash.
- **`merge_pr_with_sends_the_chosen_method`** — `packages/tddy-github/tests/pr_api_merge_method_unit.rs`
  The REST body names `squash` / `merge` / `rebase`.
- **`a_method_github_does_not_know_is_refused_before_anything_is_sent`** — `packages/tddy-github/tests/pr_api_merge_method_unit.rs`
  `fast-forward` is refused, naming it.
- **`work_item_merge_squashes_by_default_and_reports_the_method (green, after rows 5/6/8)`** — `packages/tddy-daemon-rpc/whole/wiring-tests/tests/work_item_git_tools_acceptance.rs`
  Through the exec-tool harness the fake GitHub sees `squash`; the answer names it. Written in green: the file sits in a flat-deps row.
- **`a_registered_stack_member_is_refused_with_the_reason (green, after rows 5/6/8)`** — `packages/tddy-daemon-rpc/whole/wiring-tests/tests/work_item_git_tools_acceptance.rs`
  A PR the inbox reports in a stack is refused before any merge call, naming `gh stack merge`.

## Green steps

1. Rebase onto `origin/master`; confirm the flat-deps rows this footprint waits on have landed (the queue's `needs`), then build `//packages/tddy-github:all //packages/tddy-work-queue:all`.
2. Implement `merge_pr_with` in `tddy-github` (REST body per method).
3. Carry the method through `QueueGithub`, `engine::land`, `merge_item` and the schedule model; update the work-queue fakes.
4. Parse `merge_method` in the daemon tools and RPCs (`squash` default) and pass it on; add the stack-member refusal.
5. Web: show the method on an armed merge and in Land wave.
6. Rewrite the agent docs: armed queue merge replaces `gh pr merge --auto` in worker briefs.
7. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
8. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **The contract stays out of the flat-deps-gated files.** `QueueGithub` gains `merge_with` with a refusing default body, and `land` gains a `land_with` sibling, rather than changing the signatures of `merge` and `land` — their callers and the one `QueueGithub` implementor live in `tddy-daemon-rpc` files that rows 5/6/8 move. Green switches those callers once the rows land. Alternative: change the signatures now, which would edit gated files and collide with each row's cut.
- **One exception: four one-line `merge_method: None` additions** to `Schedule` literals in `tddy-daemon-rpc` (`schedule_watch.rs`, `land/tests.rs`, `schedule_runner.rs`, `schedules/evaluate.rs`). The method belongs on the schedule, and a side map would outlive disarms. At worst a trivial rebase against rows 5/6.
- **`merge_pr_with` takes GitHub's name (`&str`), not `MergeMethod`** — `tddy-github` does not depend on the queue's format crate, and adding that edge for one enum would invert the layering. `merge_request_body` refuses an unknown name before anything is sent.
- **`merge_pr_with` beside `merge_pr`, with a refusing default body**, instead of changing `merge_pr`'s signature (36 implementations in 18 files across five crates, several in files flat-deps rows touch). Alternative: change the signature (wide churn) or default to `merge` in the default body (a silent fallback — forbidden).
- **Default `squash`**: this repository squashes every PR (`COMMIT_OR_PR_TITLE`) and the operator asked for squash; `merge` and `rebase` stay explicit.
- **Standalone**: the incident fix must not wait for the foundation stack.
- Risk: rows P126/P128/P151/P138 and the late P146 touch the daemon-rpc files; the node waits for whichever the orchestrator maps to it.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-merge-method-initial-discovery.md`)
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
