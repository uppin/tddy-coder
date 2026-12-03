# Changeset: Work item groups — model, roll-up status and `work_group_*` tools

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: [#1107](https://github.com/uppin/tddy-coder/pull/1107)
**Complexity**: 4 — five crates (changeset, work-queue, github, service proto, tool-engine + daemon-rpc), proto contract change, new GitHub REST read, rules threaded through waves/schedules/land/delete

## Initial Discovery

[2026-12-03-work-item-groups-core-initial-discovery.md](./2026-12-03-work-item-groups-core-initial-discovery.md)

## Prerequisites

Open items in [`docs/dev/todo/`](../todo/) and `packages/*/docs/code-issues/` this change runs into.

### ⚠ DURING — The GitHub inbox reads a repository with the last-registered project's credential — [`2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md`](../todo/2026-11-22-github-inbox-reads-a-repository-with-one-projects-credential.md)

The group roll-up reads its members through the same inbox path as every item today (no new reader).
Recorded, not fixed here: the rule belongs with the per-caller credential plumbing, not with groups.

### ℹ Related — `#pr-groups` 3/5 (trunk-watch vaults, standalone)

On a vault-backed daemon, the roll-up reads null until 3/5 lands, as every item's `pr_status` does
today. The tests here inject the inbox and do not depend on it.

Code issues in `packages/tddy-work-queue/docs/code-issues/` (`complexity-repoint-repoint-work-item.md`,
`complexity-pull-base-pull-base-into-node-branch.md`): unrelated — neither function is touched.

## Affected Packages

- **tddy-changeset**: [README.md](../../../packages/tddy-changeset/README.md) — `WorkItem.group`, `WorkItem.member_of`, `WorkItemGroup`, `GroupStack`
- **tddy-work-queue**: [README.md](../../../packages/tddy-work-queue/README.md), [architecture.md](../../../packages/tddy-work-queue/docs/architecture.md) — `item_ops/groups.rs`, `group_rollup.rs`, group rules in `waves`, `schedule`, `lineage`, `item_ops/nodes` (delete), inbox status reads
- **tddy-github**: [README.md](../../../packages/tddy-github/README.md) — `stacks` module: `GithubStack`, `GithubStackApi`, REST impl
- **tddy-service**: `proto/work_queue.proto` — `WorkItemStatus.group` (`GroupRollupView`, `GroupAttentionView`)
- **tddy-tool-engine**: `work_group_tools.rs` — five tool defs, `WorkGroupOp`, offering rules
- **tddy-daemon-rpc**: [architecture.md](../../../packages/tddy-daemon-rpc/docs/architecture.md) — tool dispatch and handlers, roll-up in `status_stream` and `work_queue_status`
- **tddy-agent-launch**: `project_home_prompt.md` — the orchestrator prompt names the group tools

## Related Feature Documentation

- [PRD-2026-12-03-work-item-groups.md](../../ft/coder/1-WIP/PRD-2026-12-03-work-item-groups.md)
- [pr-stacking.md](../../ft/coder/pr-stacking.md) — gains § "Work item groups"

## Summary

A work item may be a group: ordered GitHub stacks (members bottom first, optional stack number) plus
free members. A member is an ordinary item that records `member_of`. The group's status is a derived
roll-up of its members' statuses. The status stream, `work_queue_status` and a new
`work_group_status` all carry it. Five owner tools create groups and edit membership; members can be
added by PR number or by registered GitHub stack number.

## Background

See the PRD. In short: one item holds one PR. A multi-PR effort tracked as one item (n33,
#1096–#1099) shows no CI, because `item_check_summaries` reads one head per item.

## Responsibility

This PR owns:

- **Group data model** (`tddy-changeset`). `WorkItem.group: Option<WorkItemGroup>` and
  `WorkItem.member_of: Option<String>`. `WorkItemGroup { stacks: Vec<GroupStack>, free: Vec<String> }`
  and `GroupStack { number: Option<u64>, members: Vec<String> }` (members bottom first). All of them
  serde-optional.
- **Membership ops** (`tddy-work-queue::item_ops::groups`):
  - `create_group`, `add_member`, `remove_member`, `move_member` and `members_in_order`;
  - the placement type `MemberPlacement { Free { position }, Stack { index, position }, NewStack { number } }`;
  - the refusals in `GroupError`;
  - the reuse-or-adopt rule for a PR number (`member_for_pull`).
- **Roll-up** (`tddy-work-queue::group_rollup`): `MemberFacts`, `GroupRollup`, `RollupPhase`,
  `MemberAttention`, and `rollup(&[MemberFacts]) -> GroupRollup`.
- **Group rules in the existing engines.**
  - `set_dependencies` refuses a group, or a need naming a group (`LineageError::Group`).
  - `queue_waves` leaves groups out of the layering and reports each group's wave as the maximum of
    its members' waves (`QueueWaves::group_waves`).
  - `arm` / `arm_wave`: arming a merge on a group arms its open members in group order; arming a
    propagation on a group is refused (`ScheduleError::GroupPropagate`).
  - Land skips groups.
  - `delete_work_item`: deleting a group detaches its members, and deleting a member removes it
    from its group.
- **Status reads.** `inbox_reads::work_queue_status_view` attaches a `GroupRollupView` to each group's
  `WorkItemStatus` (field `group = 12`), folded from the members' own statuses.
- **GitHub stack read** (`tddy-github::stacks`): `GithubStack { number, pulls }` (bottom first), trait
  `GithubStackApi { get_stack(number), stack_of_pr(pull) }`, implemented for `RealGithubPrApi` over
  `repos/{o}/{r}/stacks/{n}` and `repos/{o}/{r}/stacks?pull_request={n}`, and `parse_stack(json)`.
- **Tools.** `work_group_create`, `work_group_add_member`, `work_group_remove_member`,
  `work_group_move_member` and `work_group_status`: their defs, the `WorkGroupOp` parsing, and the
  offering rules (owner: all; addressed: `work_group_status`). The daemon dispatches them and the
  tool's answers come back in JSON.
- The orchestrator prompt lines and the feature-doc section.

## Boundaries

- **No web change.** Rendering groups is `#pr-groups` 2/5.
- **No stack following.** Detecting upstream stack changes, the inbox stack row and the follower are
  `#pr-groups` 4/5. Here a stack is read once, when it is added.
- **No group session.** `work_group_spawn_session`, member worktrees and the group-session access
  rule are `#pr-groups` 5/5.
- **No GitHub writes.** No `gh stack link` and no PR edits.
- No change to `parents`, branches or PRs of members.

## Placement

**Streak:** `#pr-groups` — n1 of 5
**Unit:** stack `group-model` — position 1 of 4 (**n1** · n2 · n4 · n5)
**Base:** `master`
**Why stacked:** n2, n4 and n5 compile against `WorkItemGroup` / `member_of` / `GroupRollupView` and
their tests exercise this node's ops and roll-up.

## Dependencies

None. This is the stack root, based on `master`.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| — | — | — | — |

## Draft PR contract

The first push publishes:

- the model types with serde;
- the `item_ops::groups` and `group_rollup` signatures, each unimplemented body marked
  `// TODO(group-model): implement`;
- `GithubStack` / `GithubStackApi` / `parse_stack`;
- the proto `GroupRollupView` and `WorkItemStatus.group`;
- the five tool names and defs, and `WorkGroupOp`.

The failing tests for all of them come with it. The crates build and lint clean on that surface.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes. Every test drives this node's own ops over an in-memory queue, a
fake inbox, a fake `GithubStackApi` or the daemon's tool harness.
**Concurrent with:** n2 (it needs only this node's published surface), n3 (standalone).
**Blocks:** n2 (renders the model and roll-up), n4 (applies membership with these ops), n5 (spawns
on a group).

    n1 ⇒ n2, n4, n5      n2 ⇒ n5      (n3: standalone)

## Scope

- [ ] Model fields and types, serde round-trip, old queues read unchanged
- [ ] Membership ops with every refusal
- [ ] Reuse-or-adopt by PR number; whole stack by stack number
- [ ] Turn an existing PR-less item into a group
- [ ] Roll-up rules
- [ ] Group rules in dependencies, waves, schedules, land, delete
- [ ] Roll-up on the status stream and `work_queue_status`
- [ ] Five tools, dispatch, access
- [ ] Orchestrator prompt + feature doc

## Technical Changes

### State A (Current)

- `WorkItem` holds at most one PR (`pr: Option<AssignedPr>`, `packages/tddy-changeset/src/changeset/work_queue.rs:101`).
- `inbox_reads::item_check_summaries` (~L91-130) and `work_queue_status_view` (~L134) read one head
  per item, from the assigned PR or else the branch.
- Waves, schedules and land treat every item as a PR-bearing unit.
- Work tools follow a pattern:
  - names and defs in `tddy-tool-engine` (e.g. `work_item_link_tools.rs`);
  - the parsed op in `work_queue_tools.rs::WorkQueueOp`, built in `work_queue_tools/args.rs`;
  - daemon dispatch in `tddy-daemon-rpc/src/exec_tool/work_queue_tools/ops.rs::run`;
  - pure logic in `tddy-work-queue`.
- `adopt_pr_as_work_item` (`item_ops/adopt.rs:169`) adopts a PR as a node.
- No code reads GitHub's stack API. `gh_stack_membership` runs `gh stack view --json`, which reads
  local tracking only.

### State B (Target)

- A group item carries `group`; its members carry `member_of`.
- Group ops keep these invariants:
  - an item has at most one group;
  - a group is never a member and owns no PR or branch;
  - a member id appears once across the group.
- The status of a group item has `group` set to the roll-up; members keep their own statuses.
- `work_group_status` answers `{ group_id, rollup, members: [<work_queue_status item shape>] }` in
  group order.

### Delta (What's Changing)

#### tddy-changeset

The new fields and types in `changeset/work_queue.rs`, plus `WorkQueue::group_of(item_id)` and
`WorkItem::is_group()`.

#### tddy-work-queue

- New `item_ops/groups.rs` and `group_rollup.rs`.
- Edits to `lineage.rs` (`set_dependencies`), `waves.rs` (`queue_waves` + `group_waves`),
  `schedule.rs` (`arm`, `arm_wave`), `engine.rs` (land skips groups), `item_ops/nodes.rs` (delete)
  and `inbox_reads.rs` (roll-up attach).

#### tddy-github

New `stacks.rs`. The response fixture is captured from a real stack
(`gh api repos/uppin/tddy-coder/stacks/<n>`) during pass 2.

#### tddy-service

`GroupRollupView { member_count, phase, merged, open, planned, closed, checks_running, checks_failed,
checks_succeeded, repeated GroupAttentionView attention }`, `GroupAttentionView { item_id, reason }`,
`WorkItemStatus.group = 12`.

#### tddy-tool-engine / tddy-daemon-rpc

New tool module and dispatch arm. `work_group_status` is added to the addressed read set.

## Acceptance Tests

### tddy-work-queue

- `tests/work_item_groups_unit.rs`:
  - `a_group_holds_stacks_bottom_first_then_free_members`
  - `adding_an_item_that_is_already_in_another_group_is_refused`
  - `a_group_cannot_be_a_member`
  - `removing_a_member_detaches_it_and_keeps_the_item`
  - `moving_a_member_between_a_stack_and_the_free_list_keeps_one_occurrence`
  - `deleting_a_group_detaches_its_members`
  - `deleting_a_member_removes_it_from_its_group`
  - `an_existing_prless_item_becomes_the_group_and_keeps_its_sessions_and_files`
  - `an_item_with_an_assigned_pr_cannot_become_a_group`
  - `a_pull_number_reuses_the_item_holding_that_pr_or_its_head_branch`
- `tests/group_rollup_unit.rs`:
  - `a_group_is_merged_only_when_every_member_is_merged`
  - `any_open_member_makes_the_group_open`
  - `an_empty_group_reads_empty`
  - `checks_are_summed_over_the_members`
  - `members_in_conflict_needing_repoint_blocked_or_failing_are_listed_for_attention`
- `tests/group_rules_unit.rs`:
  - `dependencies_on_a_group_are_refused`
  - `a_need_naming_a_group_is_refused`
  - `a_groups_wave_is_the_highest_wave_of_its_members`
  - `arming_a_merge_on_a_group_arms_each_open_member_in_group_order`
  - `arming_a_propagation_on_a_group_is_refused_naming_its_members`
  - `arming_a_group_as_one_item_is_refused`
  - `waves_are_derived_over_the_items_with_groups_left_out` (land and every wave reader take
    `waves::wave_items`, so a group never reaches land)
  - `a_group_without_members_is_wave_zero`
- `tests/group_rollup_through_inbox_acceptance.rs`:
  - `the_status_view_carries_each_groups_rollup_with_checks_summed_over_member_heads`
  - `a_multi_pr_effort_tracked_as_a_group_shows_its_ci`
  - `a_plain_item_has_no_rollup`
- `src/item_ops/nodes/tests/delete.rs`:
  - `deleting_a_group_member_removes_it_from_its_group_and_deleting_the_group_detaches_the_rest`

### tddy-github

- `tests/github_stack_read.rs` (fixture: a real `stacks/1105` answer, trimmed —
  `tests/fixtures/stack_1105.json`):
  - `a_stack_response_parses_into_its_pulls_bottom_first`
  - `a_stack_listing_for_a_member_pr_parses_into_that_stack`
  - `a_pull_in_no_stack_lists_no_stack`
  - `a_body_that_is_not_a_stack_is_refused`

### tddy-tool-engine

- `tests/work_group_tools.rs`: `the_five_group_tools_are_advertised_in_order`,
  `every_group_tool_but_create_names_its_group`, `only_the_group_status_is_a_read` (wiring; pass)
- `src/work_group_tools/tests.rs`: `add_member_takes_exactly_one_of_item_pull_or_stack`,
  `into_is_free_or_a_stack_index`, `create_needs_a_title_unless_it_turns_an_item_into_the_group`
- Updated offering expectations (pass with the five tools): `tests/work_queue_tools_catalogue.rs`,
  `tests/work_queue_access.rs`, `tests/work_queue_vocabulary.rs`, `src/work_queue_tools/caller_records.rs`,
  `src/read_only.rs` (orchestrator allow-list); `tddy-tools/src/exec_tool_admission.rs`;
  `tddy-session-lifecycle/src/connection_service/svc_list_exec_tools_wiring.rs`;
  `tddy-daemon-rpc/tests/{stack_plan_tools_acceptance,project_home_session_tools_acceptance}.rs`

### tddy-daemon-rpc

- `tests/work_group_tools_acceptance.rs`:
  - `work_group_create_from_a_stack_number_adopts_its_prs_bottom_first`
  - `work_group_status_returns_the_rollup_and_members_in_group_order`
  (a non-owner's refusal is the shared work-tool gate, covered by the offering suites above)

## Testing Plan

- **Strategy:** pure ops and the roll-up are unit-tested over in-memory `WorkQueue`s, which is where
  the rules live. The inbox-backed status is tested with the existing fake inbox from
  `inbox_reads_acceptance.rs`. The tools are tested end to end through the daemon tool harness
  `stack_plan_tools_acceptance.rs` uses, with a fake `GithubStackApi`.
- **Not tested here:** real GitHub (a captured fixture stands in) and the web.
- Fluent-tests style, Given/When/Then, no conditionals.

## Technical Debt & Production Readiness

_(populated during development)_

## Red-phase notes (2026-12-03)

- Contract answers the green phase must keep: `work_group_create` → `{ group_id, … }`;
  `work_group_status` → `{ group_id, rollup: { phase, member_count, merged, open, planned, closed,
  checks_running, checks_failed, checks_succeeded, attention: [{ item_id, reason }] }, members:
  [{ item_id, … }] }` in group order.
- `into` on the tools takes `"free"`, `"new_stack"` or a stack index (`GroupSlot::NewStack` added
  while writing the daemon test: a stack of items without a GitHub number needs a way to start).
- The daemon's GitHub port gained `WorkQueueGithubClients::stacks_for` (default refuses), so suites
  that script no stacks are unchanged.
- Verified locally (scoped): `cargo check --all-targets` on changeset, github, work-queue,
  tool-engine, tools, session-lifecycle, daemon-rpc; the new tests fail on `unimplemented!`; the
  updated offering suites pass. `project_home_session_tools_acceptance`'s
  `a_project_home_session_starts_a_claude_cli_session_on_the_model_it_names` fails locally with
  "tddy-tools is unavailable" (no prebuilt bins in this worktree) — environment, not this change.

## Decisions & Trade-offs

- **Members are nested items** (operator, 2026-12-03). Every per-PR action and status already keys on
  item id.
- **Members are the units** for needs, waves, schedules and land (operator). The group has no needs;
  naming a group as a need is refused rather than expanded. The alternative ("needs all members") can
  come later without breaking anything.
- **A propagation armed on a group is refused.** The decision covered merges only; a propagation
  fanned across a stack is a cascade, which the group session (5/5) does deliberately.
- **The stack is read once at add time.** Following it is 4/5.
- **Roll-up is derived, never stored.** It cannot go stale and needs no migration.

## Refactoring Needed

### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)

## Validation Results

### Change Validation (@validate-changes)
### Test Validation (@validate-tests)
### Production Readiness (@prod-ready)
### Code Quality (@analyze-clean-code)

## TODO

- [x] Record initial discovery (`2026-12-03-work-item-groups-core-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Wrap docs (/pr-wrap)

## References

- `#pr-groups` nodes: n3 `feature/pr-groups/trunk-watch-vaults`, n2 `feature/pr-groups/group-rows`,
  n4 `feature/pr-groups/stack-follow`, n5 `feature/pr-groups/group-session`
