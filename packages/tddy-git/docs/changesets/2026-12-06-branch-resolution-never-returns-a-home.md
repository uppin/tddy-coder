# 2026-12-06 — Branch resolution never returns a home checkout

**Type:** Bug Fix

`find_existing_worktree_for_branch_ref` gained `is_home_checkout` and
`home_checkout_session_id`: a checkout under a project's home area
(`<repo>/.worktrees/<project>/homes/<session_id>`, or the legacy shared `<project>/home`) is
skipped in both reuse tiers — the name tier and the linked-plus-same-tip tier. A home checkout
belongs to the project-home or orchestrator session it was cut for, so a start asked to work on a
branch whose tip equals the trunk tip is no longer placed in another session's read-only home.
`home_checkout_session_id` names that session in the refusal the start paths answer with when a
request adopts a home checkout as its `repo_path`.

Closes the recorded defect in `docs/dev/todo/2026-12-03-work-on-selected-branch-can-reuse-a-home-worktree.md`
(its suggested acceptance test beside `primary_checkout_claim_acceptance.rs` landed as
`tests/branch_worktree_resolution.rs` in this crate, at the resolution point every consumer
shares).
