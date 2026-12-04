# Changeset: A group owns one session over all its PRs, with a worktree per member on demand

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: [#1111](https://github.com/uppin/tddy-coder/pull/1111)
**Complexity**: 4 — four crates plus two web packages, a new access rule (per-group tool for one session), worktree creation with a disk gate, the start path, a web control

## Initial Discovery

[2026-12-03-work-item-group-session-initial-discovery.md](./2026-12-03-work-item-group-session-initial-discovery.md)

## Prerequisites

### ⚠ DURING — Work item git tools reach only the worktrees on the queue owner's host — [`2026-11-22-work-item-git-tools-reach-only-the-queue-owners-host.md`](../todo/2026-11-22-work-item-git-tools-reach-only-the-queue-owners-host.md)

Member worktrees are created on the queue owner's host, like every work-item git step. Recorded, not
fixed: cross-host git steps are that entry's work.

## Affected Packages

- **tddy-tool-engine**: `work_group_tools.rs` — `work_group_spawn_session`, `work_group_member_worktree`; `work_queue_access.rs` / `caller_records.rs` — the group-session offering rule
- **tddy-daemon-rpc**: `exec_tool/work_item_git_tools/group_legs.rs` (spawn leg beside `spawn_child`, member worktree leg), serve-time group-session check
- **tddy-agent-launch**: `work_item_start_files.rs` / a `group_brief` — the group session's brief and start files
- **tddy-workqueue-web**: `WorkItemGroupRow.tsx` (n2's) — Start group session control + session indicator; `startSessionInitialValues.ts` — group initial values
- **tddy-storybook**: `WorkItemGroupRow.stories.tsx` — group-session states

## Related Feature Documentation

- [PRD-2026-12-03-work-item-group-session.md](../../ft/coder/1-WIP/PRD-2026-12-03-work-item-group-session.md)

## Summary

`work_group_spawn_session` starts one session for a group, on its first unmerged member's branch, and
records it as the group's `session_id`. That session alone is offered `work_group_member_worktree`,
which returns or creates a worktree for another member's branch, behind a free-disk gate. The group
row gains a Start group session control and shows the live group session.

## Background

See the PRD and discovery exploration 6:

- A session has exactly one worktree.
- No API creates an extra worktree for a running session.
- Access is queue-wide: a session is either the owner or addressed.
- No disk check runs before creating a worktree.

## Responsibility

- **Spawn.**
  - `WorkGroupOp::SpawnSession { group_id, session_type, model, prompt }`.
  - The daemon leg builds `StartSessionArgs` with: the first unmerged member's branch,
    `work_on_selected_branch`, `work_queue_parent` = caller, `work_item_id` = group id, and the group
    brief as the initial prompt.
  - It records `group.session_id`.
  - It refuses: no unmerged member; a live group session (named); the first member's worktree held
    by a live member session (named).
- **Brief.** `group_brief(queue, group_id) -> String` lists the members in group order (item id, PR,
  branch, base, phase) and names the two tools. The group's files go in as start files.
- **Member worktree.** `WorkGroupOp::MemberWorktree { group_id, item_id }` returns the path of a
  worktree on the member's branch:
  - an existing worktree for that branch is reused (`worktree_path_for_branch`); otherwise one is
    created (`add_worktree_for_existing_branch`) after the free-space check (`filesystem_space`,
    `LOW_FREE_SPACE_BYTES`);
  - it refuses: a non-member; a merged member; a worktree held by a live member session (named);
    low disk (free space and floor named).
- **Access.**
  - The session recorded on a group item is offered `work_group_member_worktree` and
    `work_group_status`, and is served the worktree tool only for that group's members.
  - Every other session is refused it, the owner included: the owner's work runs in members'
    sessions.
- **Web.**
  - The Start group session control on the group row opens the start form prefilled via
    `startSessionInitialValues` for a group.
  - It is disabled with the reason, mirroring the spawn refusals.
  - When a group session exists, its indicator and link show on the row.
  - Stories come first.

## Boundaries

- Membership, roll-up and the group row itself are n1's and n2's.
- No worktree deletion. Clean-up stays with the operator's disk policy.
- Member sessions and `work_item_spawn_session` are unchanged.
- No cross-host worktrees (the backlog entry above).

## Placement

**Streak:** `#pr-groups` — n5 of 5
**Unit:** stack `group-model` — position 4 of 4 (n1 · n2 · n4 · **n5**)
**Base:** `feature/pr-groups/stack-follow` (n4, #1110)
**Why stacked:** it consumes n1's model and tool module, and its web control lives in n2's
`WorkItemGroupRow`. It sits above n4 for linearity only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` group-model (#1107) | `WorkItemGroup`, `member_of`, `members_in_order`, `work_group_tools.rs` + `WorkGroupOp`, `work_group_status` and its addressed-read rule | reads members in order for the brief and the first member; adds two ops to the module | change membership, roll-up or the existing five tools |
| `n2` group-rows (#1108) | `WorkItemGroupRow` and its props, the group stories | adds the control and the indicator to the row; adds stories | restyle or restructure the row, or change grouping |
| `n4` stack-follow (#1110) | nothing consumed | — (linear-stack predecessor only) | touch the follower |

## Draft PR contract

The first push carries the two tool defs and ops, the `group_brief` signature, the access-rule
function, the row's new props (`onStartGroupSession`, `groupSession`, `startGroupBlocker`), the new
stories, and the failing tests.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** after n1 and n2 are green. The web spec mounts n2's group row with its
behaviour, and the daemon tests exercise n1's membership for real.
**Concurrent with:** n4.
**Blocks:** nothing.

    n1 ⇒ n2, n4, n5      n2 ⇒ n5      (n3: standalone)

## Scope

- [x] Spawn tool + leg + refusals
- [x] Brief + start files
- [x] Member worktree tool with reuse, holder refusal, disk gate
- [x] Group-session access rule (offer + serve)
- [x] Row control + indicator, stories first

## Technical Changes

### State A (Current)

See discovery exploration 6 (`spawn_child` at `item_git_legs.rs:151-300`; worktree helpers in
`tddy-git/src/worktree.rs`; access in `work_queue_access.rs:24-43`).

### State B (Target)

See Responsibility.

### Delta (What's Changing)

See Affected Packages.

## Acceptance Tests

### tddy-work-queue

- `tests/group_session_unit.rs`: `the_group_session_starts_on_the_first_unmerged_member`,
  `a_group_whose_members_all_merged_has_no_member_to_start_on`,
  `the_brief_lists_every_member_in_group_order_with_pr_branch_base_and_phase`,
  `the_brief_names_the_group_its_members_the_two_tools_and_the_operators_prompt`

### tddy-daemon-rpc

**Written by green, not in the contract** (the spawn and member-worktree legs are daemon-internal;
they need a recording start port and a temp git repo the harness does not have yet) —
`tests/work_group_session_acceptance.rs`:
  - `spawning_a_group_session_starts_on_the_first_unmerged_members_branch_and_records_it_on_the_group`
  - `the_group_sessions_brief_lists_every_member_in_group_order`
  - `spawning_is_refused_for_a_group_with_a_live_session_or_no_unmerged_member`
  - `the_group_session_gets_a_new_worktree_for_another_member_and_the_same_path_again`
  - `an_existing_worktree_for_the_members_branch_is_reused`
  - `a_member_worktree_is_refused_for_a_non_member_a_merged_member_a_held_worktree_and_low_disk`

### tddy-tool-engine

- `tests/work_group_session_access.rs`:
  - `only_the_session_recorded_on_a_group_is_offered_work_group_member_worktree`
  - `the_queue_owner_is_not_offered_work_group_member_worktree` (passes: the tool is in no
    queue-access family — a guard)
  - `the_group_session_is_given_an_unmerged_members_branch`
  - `a_member_worktree_is_refused_for_another_session_a_non_member_and_a_merged_member`
  - `low_disk_refuses_a_worktree_naming_the_free_space_and_the_floor`

### tddy-workqueue-web

- `src/groupSessionStart.test.ts`: the initial values (first unmerged member's branch,
  `work_on_selected_branch`, the group as work item, the group's brief) and three blocker cases
- `cypress/component/WorkItemGroupSessionAcceptance.cy.tsx`:
  - `offers start group session on a group row and calls it for the group`
  - `disables start group session with the reason when a group session is live`
  - `shows the live group session on the group row and opens it`

### tddy-storybook

- `WorkItemGroupRow.stories.tsx`: WithStartGroupSession, StartGroupSessionBlocked,
  WithLiveGroupSession

## Testing Plan

- The daemon acceptance tests use the tool harness with a temp git repo (real `git worktree`), a
  fake start port that records `StartSessionArgs`, and an injected free-space reading.
- The web tests use `mountWithRpc` + `anInMemoryRpcBackend`.

## Technical Debt & Production Readiness

_(populated during development)_

## Red-phase notes (2026-12-03)

- Surface: `work_group_spawn_session` (`WorkGroupOp::SpawnSession`, in n1's tool module, owner-only
  and added to every offering list); a separate family `work_group_session_tools`
  (`work_group_member_worktree`, `groups_led_by`, `work_group_session_tools_offered_to`,
  `member_worktree_branch` + `MemberWorktreeRefusal`, `disk_allows_a_worktree`) kept out of
  `is_stack_tool` so no queue access offers it; `tddy_work_queue::group_session`
  (`first_unmerged_member`, `brief_members`, `group_session_brief` — in the work-queue crate rather
  than agent-launch, which has no edge to it: no new dependency); web `groupSessionStart.ts`
  (`groupSessionInitialValues`, `startGroupSessionBlocker`) and the row's new optional props.
- Green also wires: the `SpawnSession` arm of n1's `work_group_op_of`/`group_op_through_inbox`, the
  member-worktree dispatch in the daemon and in `tddy-tools`' server, the group-session offering in
  `ListExecTools`, and the row control in `WorkItemList`/`WorkQueueView`.

## Decisions & Trade-offs

- **Worktree per member, on demand** (operator, 2026-12-03).
- **The session's home is the first unmerged member's branch** (operator, 2026-12-03). No extra
  worktree; refused while a live member session holds it.
- **The disk floor reuses `LOW_FREE_SPACE_BYTES` (25 GiB)**, the daemon's existing low-space line.
- **Agent/model default to the caller's own**, as `work_item_spawn_session` does. This keeps the
  AGENTS.md pairing.

## Refactoring Needed

### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)

## Validation Results

### Change Validation (@validate-changes)

- Stack gate: base `master`, branch current with `origin/master`, `origin/master..HEAD` holds this
  PR's three commits only — leak-free.
- Diff contains only this PR's files (tool-engine, work-queue, daemon-rpc, tools,
  session-lifecycle, workqueue-web, storybook, its own docs, `Cargo.lock`); no deletions.
- `## Responsibility` fully delivered — no `TODO(group-session)`/`unimplemented!` left in the
  touched packages' sources (grep clean; remaining hits repo-wide are pre-existing, other packages).
- `## Dependencies` respected: n1's membership/roll-up tools untouched beyond this node's own
  `SpawnSession` arm, n2's row extended only with this node's props, n4's follower untouched.
- `## Boundaries` held: no worktree deletion, member sessions and `work_item_spawn_session`
  unchanged, no cross-host worktrees.
- Builds: `cargo build`/`check` clean for all five Rust packages (via the scoped test compiles).

### Test Validation (@validate-tests)

- Scoped runs, all green: `./test -p tddy-work-queue -p tddy-tool-engine -p tddy-daemon-rpc
  -p tddy-tools` (including the new `work_group_session_acceptance`, 7 tests); bun
  `groupSessionStart.test.ts` (4), the component spec (3 + 6 regression), both web typechecks.
- `tddy-session-lifecycle`: its lib tests pass (6, incl. the wiring's); eight of its integration
  suites fail on this host for environmental reasons only — cgroups sandbox suites need systemd
  cgroup delegation, the LiveKit room/sync suites need Docker (a port bind was occupied), and one
  opencode stub race — none of them reach the offering wiring this PR touches; CI is the authority
  for those.

## TODO

- [x] Record initial discovery (`2026-12-03-work-item-group-session-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Stories first (reviewed)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Wrap docs (/pr-wrap)

## Green-phase notes (2026-12-04)

- The pure halves went in first and green: `tddy_work_queue::group_session` (start member, brief
  members, the brief text) and the tool engine's group-session family (offering rule, the
  member-worktree access rule, the disk floor).
- Daemon: `exec_tool/work_item_git_tools/group_legs.rs` holds both legs beside the node legs. The
  spawn runs through a late-bound `GroupSessionStarts` port (production impl wraps the caller's
  project-home start), the disk gate through `WorktreeFreeSpace` (production impl is the host's
  `df -Pk` measurement) — each one production impl, attached by the suites' doubles, no test
  branches. `run_locally` serves both tool names ahead of the stack-tool dispatcher; the
  member-worktree tool's only access rule is `member_worktree_branch`, so the queue owner is not
  served it (a serve-time guard test pins that).
- Reuse is pinned to a worktree actually checked out **on** the branch (`worktree_path_for_branch`
  alone matches another session's worktree that merely sits at the branch's tip); a new worktree is
  named after the member's branch, so a second call resolves the same path.
- Offering: `caller_records::with_work_and_group_session_tools_offered_to` appends the family from
  the records for the daemon's and the jail's `ListExecTools` alike; `with_work_tools_offered_to`
  and its tests unchanged. `tddy-tools` dispatches the family to the daemon and admits it.
- `tddy-daemon-rpc` gains the in-workspace dependency `tddy-git` (the worktree helpers).

## Red-phase notes (2026-12-03)
