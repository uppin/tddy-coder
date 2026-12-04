# 2026-12-03 — `work_on_selected_branch` can land in an orchestrator's or main's home checkout

**Category:** Defect (latent)
**Source:** docs/dev/1-WIP/2026-12-03-new-session-modal.md (n34)

`try_find_existing_worktree_for_branch_ref` (`tddy-git/src/worktree.rs:173-223`) has a second
tier: when no checkout is on the branch by name, it reuses any `/.worktrees/` checkout whose HEAD
equals the branch tip. A home worktree (`.worktrees/<project>/homes/<session>`, detached at trunk)
qualifies. So an ordinary session asked to work on the trunk branch can share a read-only session's
home and write it.

n34's primary-checkout claim covers only the project's primary checkout (`main_repo_path`).

**Why deferred:** home checkouts are not the primary checkout, and changing the reuse rule touches
every `work_on_selected_branch` caller.

**What closing it takes:** exclude `homes/` checkouts from the HEAD-match tier, or refuse with
FAILED_PRECONDITION naming the home's session. Add an acceptance test beside
`primary_checkout_claim_acceptance.rs`.
