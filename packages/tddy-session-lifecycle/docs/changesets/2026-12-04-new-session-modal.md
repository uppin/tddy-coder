# 2026-12-04 — Workspace placement and primary-checkout acceptance tests

**Type:** Feature

Three acceptance suites pin the daemon half of n34: `workspace_session_placement_acceptance` (8,
in-process — home directory, adopted directory, no project, the refusals naming their field),
`remote_target_session_acceptance` (+4, serial SSH stand-in — a workspace session on a target, its
deletion, the target user's home, the `repo_path`-with-target refusal) and
`primary_checkout_claim_acceptance` (4, serial over a live tmux agent — both refusals naming the
holder, plus the release and own-worktree guards). `tmux_agent_support` gained
`primary_checkout()`, an accessor on the registered repo.
