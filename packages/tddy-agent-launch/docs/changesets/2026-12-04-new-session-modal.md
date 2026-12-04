# 2026-12-04 — Workspace sessions adopt a directory, the home, or a target

**Type:** Feature

`workspace_placement.rs` resolves a `workspace` start into one of four placements — a worktree cut
on this host, one cut on the start's target (through `remote_worktree_through`, now `pub(crate)`,
reused rather than copied), a directory adopted as it is (`repo_path`), or the OS user's home
directory — with the target's shell resolved through `shell_for_session_target` and the target
login's home probed through it. The refusals name their field. `svc_start_session_core` gained two
named calls, one per rule: `refuse_home_directory_outside_workspace` and, beside
`owned_branch_conflict`, `refuse_a_held_primary_checkout` (its body in
`svc_pr_status_for_caller.rs`).

Product: [Remote-codebase mode § Workspace placement](../../../../docs/ft/daemon/remote-codebase-mode.md#workspace-placement),
[Project concept § The primary-checkout claim](../../../../docs/ft/daemon/project-concept.md#the-primary-checkout-claim).
