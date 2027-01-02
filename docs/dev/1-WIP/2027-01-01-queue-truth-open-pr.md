# Changeset: Opening a pull request through the queue assigns it to the item

**Date**: 2027-01-01
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — four packages (work-queue, tool-engine, daemon-rpc, tddy-tools admission) and a GitHub write
**Snapshot mode:** full
**Streak:** `#queue-truth` n3/12 — branch `feature/queue-truth/open-pr`
**Implementer sizing:** [G] Sonnet · high · [W] Opus · low

## Affected Packages

- `tddy-work-queue`
- `tddy-tool-engine`
- `tddy-daemon-rpc`
- `tddy-tools`
- `tddy-github` (the real client opens the draft)

## Related Feature Documentation

- PRD: [`PRD-2027-01-01-queue-truth-open-pr.md`](../../ft/coder/1-WIP/PRD-2027-01-01-queue-truth-open-pr.md)
- [`docs/ft/coder/pr-stacking.md`](../../ft/coder/pr-stacking.md) — the work queue product reference
- [`packages/tddy-session-activity/docs/session-notifications.md`](../../../packages/tddy-session-activity/docs/session-notifications.md) § Work-queue changes, § The pull-request watch
- Initial discovery: [`2027-01-01-queue-truth-open-pr-initial-discovery.md`](2027-01-01-queue-truth-open-pr-initial-discovery.md)

## Summary

A new owner tool `work_item_open_pr { item_id, base?, title?, body?, draft }` opens the item's pull request as the project's GitHub account from the item's branch (its line parent's branch, else the trunk, as base; the item's title and description by default) and assigns it to the item in the same call, so the queue knows every PR the streak opens. Reading stays through the queue (`work_pr_read`, `work_queue_status`).

## Background

**Operator intent (2027-01-01):** the work queue becomes the single source of truth and the common
ground between the orchestrator agent and the operator. The orchestrator acts only through the queue
and learns of changes only from its activity events; the operator sees the live state in the queue
view; outside events sync into the daemon-side state, and each change fires an activity event and
refreshes the UI.

**State A for this node:**

- No tool opens a PR: `create_pr` is a pass-through at `daemon-rpc/src/exec_tool/work_queue_tools.rs:250` that no op calls; agents run `gh pr create` and then `work_item_assign_pr`.
- `work_item_assign_pr` reads the PR as the project account and records `WorkItem.pr` (`ops.rs:240-258`); the PR watch subscription follows assignment (`pr_watch_sync.rs`).

**State B:**

- `work_item_open_pr` opens the PR (`GithubPrApi::create_pr`), then assigns it through the existing assignment path (same refusals: an item already recording another branch or PR is refused before anything is written on GitHub).
- An item with no pushed branch is refused, naming the push to make.
- The answer is the queue after the change; the PR watch subscribes as for an assignment.

## Scope

- [ ] **Queue op**: `item_ops/open_pr.rs` — base resolution, defaults, refusal order (queue checks before the GitHub write).
- [ ] **Tool**: definition (owner only) and daemon handler.
- [ ] **Admission**: `tddy-tools` exec-tool admission list.
- [ ] **Agent docs**: briefs open PRs with `work_item_open_pr` instead of `gh pr create`.

## File footprint

Every file this node is expected to create or edit, with the flat-deps allowlist rows whose cut
touches the same file (orchestrator's overlap list of 2027-01-01). Pass 2 and `/green` keep it
accurate; a file added later is added here.

| Path | Change | Overlapping flat-deps rows |
|---|---|---|
| `packages/tddy-work-queue/src/item_ops/open_pr.rs` | new | none |
| `packages/tddy-work-queue/src/item_ops/mod.rs` | edit — `mod` line | none |
| `packages/tddy-work-queue/tests/open_pr_acceptance.rs` | new | none |
| `packages/tddy-tool-engine/src/work_item_open_pr_tools.rs` | new — definition | none |
| `packages/tddy-tool-engine/src/{lib.rs, work_queue_access.rs}` | edit — register, owner only | none |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/open_pr_ops.rs` | new — handler | none (new file) |
| `packages/tddy-daemon-rpc/src/exec_tool/{work_queue_tools.rs, project_home.rs}` | edit — `mod` + routing | P126/P128 (row 5), P151 (row 6) |
| `packages/tddy-work-queue/{api/items.rs, api/engine.rs, src/port.rs}` | edit — `OpenPrInput` moves to the api; `QueueItems::open_item_pr` | none |
| `packages/tddy-daemon-rpc/src/work_queue/scripted_engine.rs` | edit — the scripted engine's `open_item_pr` (unscripted) | none |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools/{ops.rs, stack_tools.rs}` | edit — dispatch, vault gate, PR-watch sync | none |
| `packages/tddy-tool-engine/src/{work_queue_tools.rs, work_queue_tools/{args,defs,caller_records}.rs, read_only.rs}` | edit — op, arguments, offered list | none |
| `packages/tddy-tool-engine/tests/work_queue_tools_catalogue.rs`, `packages/tddy-daemon-rpc/whole/worktree-tests/tests/project_home_session_tools_acceptance.rs` | edit — the tool in each exact list | none |
| `packages/tddy-agent-launch/src/project_home_prompt.md` | edit — the orchestrator prompt names the tool | none |
| `packages/tddy-github/src/pr_api.rs`, `packages/tddy-github/tests/pr_api_create_pr_unit.rs` | edit/new — the real client opens a draft (`create_draft_pr`, `create_pr_payload`) | none |
| `packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs` | edit — the recording client forwards `create_draft_pr`, with the `mod` line | P126/P128 (row 5), P151 (row 6) |
| `packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs` | edit — the new tool name (after P383 #1711, tool definitions stay in `tddy-tool-engine/src/` and no `tddy-tools/src` edit is needed) | P383 #1711 (needs) |
| `packages/tddy-daemon-rpc/whole/wiring-tests/tests/stack_plan_tools_acceptance.rs` | edit — tool cases | verify |
| `.agents/commands/{green-yolo,plan-streak,yolo-streak}.md` | edit — open PRs through the queue | none |

## Responsibility

- Owns `work_item_open_pr` (definition, queue op, handler) and its admission.
- Owns the agent-doc change from `gh pr create` to the queue tool.

## Boundaries

- Does not change assignment, the PR watch, or `work_pr_read`.
- Does not add signals (n1) or turn PR changes into item state (n7).
- Does not let an addressed (non-owner) session open a PR.

## Placement

**Streak:** `#queue-truth` — n3 of 12
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak and no node depends on it.

## Dependencies

None in the streak: this PR consumes no other node's surface or behaviour.

## Draft PR contract

The **first push** of this PR (pass 2, commit 2) — never its deliverable. `/green` implements the same
surface in this PR.

- `tddy_work_queue::item_ops::open_pr::{open_item_pr, OpenPrInput}` (body refuses, `TODO(open-pr)`); `GithubPrApi::create_draft_pr` (default body refuses); `tddy_tool_engine::work_item_open_pr_tools::{WORK_ITEM_OPEN_PR, work_item_open_pr_tool_def}` (defined, not yet offered); the failing tests. The daemon handler, routing and admission are green's, after flat-deps rows 1/2/5/6 land.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes — the queue op is tested with a fake `GithubPrApi`; the tool through the existing harness
**Concurrent with:** n1 `state-sync`, n2 `merge-method`
**Blocks:** none
**Flat-deps gate:** P383 #1711 for the admission acceptance test; P126/P128 and P151 for the daemon-rpc routing. Contracts proceed now.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4, n5, n6, n7, n8, n9, n10   n4, n5 ⇒ n11   n6 ⇒ n12   (n2, n3: standalone)

## Acceptance tests (planned)

- **`opening_an_items_pr_assigns_it_to_the_item`** — `packages/tddy-work-queue/tests/open_pr_acceptance.rs`
  A draft opened from the item's branch onto its line parent's branch with the item's title and description; `WorkItem.pr` records number, URL and head.
- **`a_root_items_pr_is_based_on_the_trunk`** — `packages/tddy-work-queue/tests/open_pr_acceptance.rs`
  No parent → base = the trunk.
- **`the_caller_may_name_the_base_title_body_and_a_ready_pr`** — `packages/tddy-work-queue/tests/open_pr_acceptance.rs`
  Given base/title/body and `draft: false` reach GitHub as given.
- **`an_item_that_already_has_a_pr_is_refused_before_github_is_called`** — `packages/tddy-work-queue/tests/open_pr_acceptance.rs`
  Refusal names the assigned PR; the fake records no call.
- **`an_item_without_a_pushed_branch_is_refused_naming_the_push`** — `packages/tddy-work-queue/tests/open_pr_acceptance.rs`
  No branch → refused naming the push; nothing written.
- **`work_item_open_pr_is_offered_to_the_queue_owner_only`** — `packages/tddy-tool-engine/tests/work_queue_access.rs`
  Owner is offered it; an addressed session is not.

## Green steps

1. Rebase onto `origin/master`; check the queue `needs` (rows 1, 2, 5, 6) are met before editing the admission list and daemon routing.
2. Implement `open_item_pr` with refusals before the GitHub write; pass `open_pr_acceptance`.
3. Tool definition + owner-only access; daemon handler in the new `open_pr_ops.rs`; routing line.
4. Admission line in `tddy-tools`; harness case.
5. Agent docs.
6. Run the scoped gates for every package in the footprint (`./test -p <pkg>`, `scripts/bazel-lint.sh //packages/<pkg>:all`; for web, the one `:component-<n>` group holding this node's spec) and say which packages were verified.
7. Update this changeset's `## File footprint` with any file the implementation added, then commit and push the milestone (`/green` pushes at every milestone).

## Decisions & Trade-offs

- **No `tddy-tools/src/exec_tool_admission.rs` edit (flat-deps, 2027-01-01).** After P383 (#1711), `work_*` tool definitions stay in `tddy-tool-engine/src/`, and a new queue tool needs no edit in `tddy-tools/src`; only its name goes in `packages/tddy-tools/whole/tests/exec_tool_admission_acceptance.rs`. This node needs #1711.
- **Drafts by default, through a new `GithubPrApi::create_draft_pr`** with a refusing default body. The streak workflow opens drafts, and the twelve existing fakes stay untouched. Alternative: a `draft` flag on `create_pr`, which changes every implementor.
- **The tool is defined but not offered in the contract.** Offering it without its daemon handler would advertise a tool that fails, and the handler, routing and admission files sit in flat-deps rows 1/2/5/6. Green offers it with its handler once those rows land.
- **"Pushed" is read as "the item records a branch"** — GitHub refuses a PR whose head is not pushed, and the queue learns a branch at spawn or on assignment. Alternative: a remote ref check through git, which adds a git port to a queue operation.
- **Queue checks before the GitHub write**, so a refused call leaves no orphan PR.
- **Standalone**: no node needs it; it needs no node.
- Risk: rows 1, 2, 5, 6 touch the admission list and routing files.

- **Flat-deps rows 5/6 (P126/P128, P151) have not landed (green, 2027-01-02)**: their `tools/flat-dependencies/allowlist/` files are still in the tree. The handler is routed through today's files (`work_queue_tools.rs` `mod` line, `ops.rs` dispatch, `stack_tools.rs` vault gate) and adds no dependency edge of its own — `tddy-daemon-rpc` reaches the queue op through the engine port. The rows' owners rebase over a three-line routing addition.
- **The queue op is reached through the engine port (green, 2027-01-02).** `tddy-daemon-rpc` does not depend on `tddy_work_queue::item_ops` from production code (deep → deep needs an `:api`), so `OpenPrInput` moved to `tddy-work-queue/api/items.rs` (re-exported from `item_ops::open_pr`, so the contract's import path holds) and `QueueItems` gained `open_item_pr`. Alternative: call `item_ops` directly from the daemon, which adds an edge.
- **Offered with its handler (green).** The tool joins the owner's list after the group tools (before the git tools) in the same change as its handler; it is also in the project-home allowed list, as every stack tool is.
- **Answer shape (green).** `{ item_id, pr: { number, url, head_branch } }`, as `work_item_assign_pr` answers, read back from the queue after the write. Alternative: the whole queue — rejected as every other queue write answers the item.
- **Verification is CI only (green, 2027-01-02).** The host is under the disk floor for a local Bazel build; every gate below is read from the PR's checks.

- **The real GitHub client opens drafts (validate-changes, 2027-01-02).** The contract's `create_draft_pr` refused by default and only test fakes implemented it, so the tool would have failed in production. `RealGithubPrApi` now posts `"draft": true` (`create_pr_payload`, unit-tested) and the daemon's recording client forwards it. Found by reading the diff, not by a test — `tddy-github` is a fifth package in the footprint.

## Validation Results

Stack gate: stack branch (standalone, base `master`); current on `origin/master`; leak check clean (this PR's commits only). Snapshot mode: full (off). Build/lint/tests: read from CI (disk floor). Boundaries respected: no assignment, PR-watch, `work_pr_read` or signal code changed.

## TODO

- [x] Record initial discovery (`2027-01-01-queue-truth-open-pr-initial-discovery.md`)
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
