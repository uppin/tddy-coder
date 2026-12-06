# 2026-12-06 — A start never removes a reused worktree and never lands in a home checkout

**Type:** Bug Fix

A `StartSession` with `branch_worktree_intent = work_on_selected_branch` on a branch that already
had its own worktree (`.worktrees/<branch-slug>`, holding an uncommitted file) removed that
worktree — losing the uncommitted file — and placed the new session in another orchestrator's
read-only home worktree (`.worktrees/<project>/homes/<session-id>`). Two defects combined:

1. **A reused worktree was recorded as the session's own.** The reuse arms of
   `setup_worktree_for_session_with_integration_base` and
   `setup_worktree_for_session_with_optional_chain_base` (`tddy-session-worktree`) wrote the
   existing worktree into `Changeset.worktree`. `records_its_own_worktree`
   (`tddy-session-activity`) reads that field as "the daemon cut this for the session", so every
   teardown that followed — a cancelled or deadline-overrun start's undo
   (`remove_what_a_start_created` → `delete_session_as` → `delete_session_directory`), a jailed
   checkout's teardown, a delete — force-removed a checkout the daemon never cut, with the
   uncommitted work it held. The close path already guards (`another_live_session_works_in`);
   the delete path does not.
2. **Branch resolution returned a home checkout.** The second tier of
   `find_existing_worktree_for_branch_ref` (`tddy-git`) matched any checkout under `.worktrees/`
   whose HEAD equals the branch tip. A home checkout — detached at the trunk — qualifies, so a
   start on a branch whose tip equals the trunk tip was placed in another session's home, and
   recorded that home as its own worktree, so its teardown would have removed the other session's
   home as well.

## What changed

- `tddy-git`: `find_existing_worktree_for_branch_ref` skips home checkouts in both tiers
  (`is_home_checkout`); `home_checkout_session_id` names the home's session.
- `tddy-session-worktree`: the reuse arms record `repo_path` and `branch` but never
  `Changeset.worktree` — restoring the documented contract that the changeset gains `worktree`
  only when the daemon cut the worktree for the session. `work_on_selected_branch` still reuses
  and shares the branch's existing worktree; only the ownership claim is gone.
- `tddy-agent-launch`: a start that names a home checkout as its `repo_path` — a `workspace`
  placement or a CLI harness session's adopted checkout — is refused, naming the home's session.

## Intent: reuse, not refusal

The code and docs intend **reuse**, not refusal: `session-branch-conflict.md` makes
`work_on_selected_branch` the "add another agent" choice that deliberately shares the owning
session's worktree, and the branch-conflict acceptance asserts the share. The defect was never the
share; it was the ownership record that made every teardown treat the shared checkout as
disposable.

## Acceptance tests

- `tddy-git` `tests/branch_worktree_resolution.rs` — a session home and the legacy shared home are
  never returned for a branch, whatever their tip; the branch's own worktree is returned when a
  home shares its tip.
- `tddy-session-worktree` `tests/reused_worktree_ownership.rs` — a start reusing an existing
  worktree records no worktree of its own and the uncommitted file survives; a cut worktree is
  recorded as the session's own (control).
- `tddy-agent-launch` — the home-refusal helper, and a `provision_cli_worktree` test refusing a
  `repo_path` under a project's home area.
- `tddy-session-lifecycle` `session_branch_conflict_acceptance.rs` — the share assertion reads the
  fixed recording (`repo_path` names the shared worktree; no ownership claimed).

## Deferred and closed records

- Closed and deleted: `docs/dev/todo/2026-12-03-work-on-selected-branch-can-reuse-a-home-worktree.md`
  — the home reuse this changeset excludes. Final state: the defect is fixed at the resolution
  point (`tddy-git`), with the acceptance test in `tddy-git`'s `tests/branch_worktree_resolution.rs`
  rather than beside `primary_checkout_claim_acceptance.rs`, since every consumer of the resolution
  (work-queue pull-base, group legs, the primary-checkout claim) shares the exclusion.
- New future enhancements recorded in `docs/dev/todo/`: the delete path has no "another live
  session works in it" guard the close path has, and
  `add_worktree_for_existing_branch`'s detach + `--ignore-other-worktrees` fallback can put a
  branch checked out in the primary checkout into a second worktree.

## Validation

- Scoped local runs (packages touched): `./test -p tddy-git`, `./test -p tddy-session-worktree`,
  `./test -p tddy-agent-launch`, and `./test -p tddy-session-lifecycle -- primary_checkout
  work_on_selected unfetched_branch effective_spawn` — all green, plus
  `cargo clippy -p <each> -- -D warnings` and `cargo fmt`. The heavier local gates were stopped
  and left to CI (disk).
