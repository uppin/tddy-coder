# 2026-12-04 — StartSessionRequest.home_directory (53)

**Type:** Feature

`session.proto` gains `StartSessionRequest.home_directory` (field 53 — master's #1103 took field 52
for `forward_ssh_agent`): a `workspace` session runs in its OS user's home directory, or in the
target login's home on its target, instead of cutting a worktree. Refused with
INVALID_ARGUMENT, naming the field, together with `repo_path`, any branch field, or a non-`workspace`
session type. The stale `session_role` comment (43) is corrected.

Product: [Remote-codebase mode § Workspace placement](../../../../docs/ft/daemon/remote-codebase-mode.md#workspace-placement).
