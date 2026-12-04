# 2026-12-04 — start_workspace_session_on takes the resolved placement

**Type:** Feature

`WorkspacePlacement` — Cut, CutOnTarget, Adopt, Home — and the `RemoteWorkspaceCut` port moved into
`workspace_session.rs`; `start_workspace_session_on` takes the resolved placement, the project
requirement lives only in the cut arms, and the adoptive placements record the directory as the
session's `repo_path` and no worktree of their own, so close and delete never remove what the
daemon did not create.

Product: [Remote-codebase mode § Workspace placement](../../../../docs/ft/daemon/remote-codebase-mode.md#workspace-placement).
