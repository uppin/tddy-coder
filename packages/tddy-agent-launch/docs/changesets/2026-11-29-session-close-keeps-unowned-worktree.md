# 2026-11-29 — Home sessions are cut their own worktree; a resumed one migrates to it

**Type:** Bug Fix

- `cli_session_worktree.rs`: `CliWorktreeStart` carries the start's `session_role`, and
  `provision_cli_worktree` cuts a project-home or orchestrator session (`is_orchestrator_role`) its
  **own** home worktree — `ensure_session_home_worktree`, a detached checkout of the project at its
  trunk ref under `<repo>/.worktrees/<project_id>/homes/<session_id>` — recorded in the changeset
  the way every daemon cut records itself (`worktree`, `repo_path`, no branch), with the cut's base
  reported on the start's progress under the trunk ref. Neither the shared home is adopted any more
  nor is a client `repo_path` honoured for a home role.
- `project_home_start_spec.rs`: `on_home_worktree` no longer takes a worktree path and clears
  `repo_path` — placement decides the project, role and managed mode; provisioning decides the
  worktree, which is where the session id is known.
- `svc_ensure_project_home.rs`: a set-up or replace no longer fast-forwards a shared home — the new
  session's own worktree is cut fresh at the trunk, and a replaced main keeps its own worktree to
  resume in; a stopped main's resume fast-forwards its own.
- `orchestrator_start.rs`: `place_an_orchestrator` places without cutting; the resume-side
  `fast_forward_a_resumed_orchestrators_home` becomes
  `settle_a_resumed_home_sessions_worktree` (`&mut SessionMetadata`), which migrates a session
  still recording the legacy shared home to its own worktree — ensured at the trunk, its changeset
  and `.session.yaml` rewritten to name it before the resume reads them — and then fast-forwards
  it, for both orchestrator and project-home roles.
