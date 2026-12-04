# 2026-12-04 — Workspace sessions adopt a directory, the home, or a target; the primary-checkout claim

Two daemon behaviours the New session modal's Shell and Main checkout kinds stand on:

- **Workspace placement.** A `session_type: "workspace"` start — a session with no agent — now
  runs in one of four placements, resolved before anything of the session exists: a worktree cut on
  this host (as before), a worktree cut **on the start's `target`** through the same remote cut an
  agent session uses (recorded with the target and its owner, removed on delete), a directory
  **adopted** as it is (`repo_path`, canonicalized, must be a directory), or the **home directory**
  (`StartSessionRequest.home_directory`, the OS user's home or the target login's home). The
  adoptive placements record the directory as the session's `repo_path` and no worktree of their
  own, so close and delete never remove what the daemon did not create; `project_id` is optional
  for them. The refusals name their field: `home_directory` with `repo_path`, any branch field, or
  a non-`workspace` session type; `repo_path` with a target.
- **The primary-checkout claim.** A start whose agent session would work in a registered project's
  primary checkout (`main_repo_path` on the serving host) is refused **FAILED_PRECONDITION** naming
  the live session already working there — through `repo_path` naming the checkout, or through
  `work_on_selected_branch` selecting the branch the checkout is on. A stopped holder holds
  nothing; a `workspace` session neither takes the claim nor is refused by it.

See [Remote-codebase mode § Workspace placement](remote-codebase-mode.md#workspace-placement) and
[Project concept § The primary-checkout claim](project-concept.md#the-primary-checkout-claim).
