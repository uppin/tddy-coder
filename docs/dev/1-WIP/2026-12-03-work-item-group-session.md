# Changeset: A group owns one session over all its PRs, with a worktree per member on demand

**Date**: 2026-12-03
**Status**: 🚧 In Progress
**Type**: Feature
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

- [ ] Spawn tool + leg + refusals
- [ ] Brief + start files
- [ ] Member worktree tool with reuse, holder refusal, disk gate
- [ ] Group-session access rule (offer + serve)
- [ ] Row control + indicator, stories first

## Technical Changes

### State A (Current)

See discovery exploration 6 (`spawn_child` at `item_git_legs.rs:151-300`; worktree helpers in
`tddy-git/src/worktree.rs`; access in `work_queue_access.rs:24-43`).

### State B (Target)

See Responsibility.

### Delta (What's Changing)

See Affected Packages.

## Acceptance Tests

### tddy-daemon-rpc

- `tests/work_group_session_acceptance.rs`:
  - `spawning_a_group_session_starts_on_the_first_unmerged_members_branch_and_records_it_on_the_group`
  - `the_group_sessions_brief_lists_every_member_in_group_order`
  - `spawning_is_refused_for_a_group_with_a_live_session_or_no_unmerged_member`
  - `the_group_session_gets_a_new_worktree_for_another_member_and_the_same_path_again`
  - `an_existing_worktree_for_the_members_branch_is_reused`
  - `a_member_worktree_is_refused_for_a_non_member_a_merged_member_a_held_worktree_and_low_disk`

### tddy-tool-engine

- `tests/work_group_session_access.rs`:
  - `only_the_session_recorded_on_a_group_is_offered_work_group_member_worktree`
  - `the_queue_owner_is_not_offered_work_group_member_worktree`

### tddy-workqueue-web

- `cypress/component/WorkItemGroupSessionAcceptance.cy.tsx`:
  - `offers start group session on a group row and opens the form prefilled for the group`
  - `disables start group session with the reason when a group session is live`
  - `shows the live group session on the group row`

## Testing Plan

- The daemon acceptance tests use the tool harness with a temp git repo (real `git worktree`), a
  fake start port that records `StartSessionArgs`, and an injected free-space reading.
- The web tests use `mountWithRpc` + `anInMemoryRpcBackend`.

## Technical Debt & Production Readiness

_(populated during development)_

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
### Test Validation (@validate-tests)

## TODO

- [x] Record initial discovery (`2026-12-03-work-item-group-session-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Stories first (reviewed)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Wrap docs (/pr-wrap)
