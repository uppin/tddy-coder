# Move Session Pointers to tddy Home and Remove Repo .tddy/session.json - PRD

**Date**: 2026-12-15
**PRD Type**: Architecture Change

## Affected Features

- **Primary Feature**: [Claude CLI Session](../claude-cli-session.md) - CLI session pointers move out of git worktrees into `<tddy_home>/sessions/<session_id>/session.json`, discovered via a per-session `bin/tddy-tools` wrapper on `PATH`
- **Related Feature 1**: [Cursor CLI Session](../cursor-cli-session.md) - Same per-session `<tddy_home>` pointer + `PATH` wrapper; zero `.tddy/session.json` in worktrees
- **Related Feature 2**: [Session Agent Roster](../session-agent-roster.md) - Inline-MCP Codex headless conversations write `<tddy_data_dir>/headless/<conv>/session.json` and pass `--session-file` directly to `tddy-tools --mcp`
- **Related Feature 3**: [Managed Codebase Workflow](../../coder/managed-codebase-workflow.md) - Headless workflow turns write `session.json` + `bin/tddy-tools` wrapper in the session directory (never in the repository)
- **Related Feature 4**: [Session Notifications](../session-notifications.md) - `tddy-tools notify` / `rename-session` from an agent shell reaches its session through the per-session `PATH` wrapper from any working directory

## Summary

Eliminate `.tddy/session.json` inside repositories and remove the upward directory walk (`find_session_pointer`) completely. Every session stores its `session.json` (`0600`) inside `<tddy_home>` (`<tddy_data_dir>/sessions/<session_id>/session.json`, `<tddy_data_dir>/headless/<conv>/session.json`, or `$HOME/.tddy/sessions/<session_id>/session.json` on remote targets) and gives the launched agent a per-session wrapper `<session_dir>/bin/tddy-tools` on `PATH` that execs the real `tddy-tools` binary with `--session-file <pointer>`.

## Background

Writing `.tddy/session.json` inside a repository checkout and having `tddy-tools` walk upward from `cwd` caused structural cross-session isolation bugs:
1. Linked worktrees (including project-home worktrees at `<repo>/.worktrees/<project>/homes/<id>`) sit inside the parent repo checkout, so any session without its own pointer climbed into another session's `<repo>/.tddy/session.json`.
2. Every launch had to mutate `.git/info/exclude` inside user repositories and created a single shared pointer slot per checkout.
3. Operator decision (2026-12-15): `.tddy/session.json` must go away completely — no tddy session pointer files should be created inside repositories; per-session files belong in `<tddy_home>`, exposed to agent shells via a per-session `bin/tddy-tools` `PATH` wrapper passing `--session-file` (preserving zero `TDDY_*` variables in agent environments).

## Proposed Changes

### What's Changing
- **Shared wrapper & home-pointer helpers (`tddy-agent-backend::session_pointer`)**:
  - Add `write_session_tools_wrapper_on(fs, bin_dir, real_tddy_tools, pointer_path) -> Result<PathBuf, SessionPointerError>` (and `write_session_tools_wrapper` + `prepend_path_entry(env, bin_dir)`): writes an executable (`0755`) POSIX shell wrapper `<bin_dir>/tddy-tools` executing `exec '<real_tddy_tools>' --session-file '<pointer_path>' "$@"`.
  - Delete `SESSION_POINTER_FILE` (`".tddy/session.json"`), `find_session_pointer`, and `find_session_pointer_on`.
- **All 4 writers migrated out of repositories**:
  1. **CLI agents (`tddy-agent-launch`)**: local launches write `<session_dir>/session.json` (`0600`) + `<session_dir>/bin/tddy-tools` (`0755`), prepend `<session_dir>/bin` to the agent's `PATH`, and remove `<session_dir>/session.json` on exit/delete (never touching `worktree` or `info/exclude`). Remote/SSH launches write `$HOME/.tddy/sessions/<session_id>/session.json` + wrapper on the target without touching `worktree` or `info/exclude`.
  2. **Headless workflow turns (`tddy-agent-backend`)**: `TurnFiles` writes `session.json` + `bin/tddy-tools` into `request.session_dir` (or a temporary scratch dir under `$TMPDIR` when `session_dir` is `None`, removed on drop) and prepends `bin/` to `SpecHeadlessBackend::child_env`'s `PATH` — never writing `.tddy/session.json` in `workdir` and never mutating `info/exclude` for the pointer.
  3. **Split sessions (`tddy-session-split` + `tddy-agent-launch::split_session_pointers`)**: write `<session_dir>/context/session.json` (instead of `.tddy/session.json`) and install `<session_dir>/bin/tddy-tools` on the split agent's `PATH`.
  4. **Inline-MCP headless Codex conversations (`tddy-session-lifecycle::coding_agent_launcher::headless`)**: write `<scratch_dir>/session.json` (instead of `.tddy/session.json`) and pass `--session-file <scratch_dir>/session.json` in the `McpServerSpec` args.
- **Remove upward directory walk from `tddy-tools::session_source`**:
  - Resolution order becomes strictly: (1) `--socket`, (2) `--session-file`, (3) environment (`TDDY_REMOTE_*`, `TDDY_SANDBOX_TOOL_IPC`, `TDDY_SESSION_ID`, `TDDY_SOCKET`), else `SessionNotFound::Nowhere` (updating the error message to stop claiming an upward `.tddy/session.json` search).

### What's Staying the Same
- Agent processes still receive **zero** `TDDY_*` environment variables (`agent_env_allow_list` and `exec_shell_no_tddy_env` stay intact).
- `SessionPointer` JSON schema (`socket`, `repo_dir`, `session_dir`, `remote`, `notify`, `owner`) and `SessionPointerOwner` liveness/socket refusal checks (`OwnerGone`, `SocketMissing`, `Invalid`) stay unchanged.
- MCP servers registered with `TDDY_REMOTE_*` / `TDDY_SOCKET` / `TDDY_SANDBOX_TOOL_IPC` continue to resolve from environment first (`#session-isolation` 1/5).

## Impact Analysis

### Technical Impact
- `tddy-agent-backend`: add `write_session_tools_wrapper{,_on}` and `prepend_path_entry`; update `TurnFiles` and `SpecHeadlessBackend`; remove `SESSION_POINTER_FILE` and `find_session_pointer{,_on}`.
- `tddy-agent-launch`: update `cli_session_pointer`, `slot_files_over_shell`, `launch_manifest`, `split_session_pointers`, `opencode_cli_spawn/{start_steps,resume,harness_launch}`, `svc_signal_delete_session`.
- `tddy-session-split`: update `split_session` and `svc_spawn_split_agent`.
- `tddy-session-lifecycle`: update `coding_agent_launcher/headless.rs`.
- `tddy-tools` & `tddy-tools-cli`: remove legacy upward walk from `session_source.rs`; update tests that seeded `<worktree>/.tddy/session.json` to use `--session-file` or the per-session wrapper.

### User Impact
- Zero `.tddy/session.json` files are ever created in user repositories or worktrees, and `.git/info/exclude` is no longer touched for session pointers.
- Shell commands run by an agent (`tddy-tools submit`, `notify`, `rename-session`, `send`, `monitor`, `git-ssh`) work from **any** `cwd`, never collide across sessions in the same repo, and never inherit a parent repo's pointer.

## Implementation Plan

1. Add `write_session_tools_wrapper{,_on}` and `prepend_path_entry` in `tddy-agent-backend::session_pointer`.
2. Migrate `TurnFiles` / `SpecHeadlessBackend` to write `session.json` + `bin/tddy-tools` into `session_dir` (or temp scratch dir) and prepend `bin/` to `PATH`.
3. Migrate `tddy-agent-launch` (CLI local + remote), `tddy-session-split`, and `tddy-session-lifecycle` (headless Codex) to `<tddy_home>` `session.json` + `bin/tddy-tools` / `--session-file`.
4. Delete `SESSION_POINTER_FILE` and `find_session_pointer{,_on}` from `tddy-agent-backend` and remove the upward walk fallback from `tddy-tools::session_source`.
5. Update all existing pointer tests across affected crates and verify green.

## Acceptance Criteria

- [ ] No session launch (CLI local, CLI remote/SSH, headless workflow turn, split session, headless Codex conversation) writes `.tddy/session.json` inside any repository or worktree
- [ ] A per-session `bin/tddy-tools` wrapper in `<session_dir>/bin/` runs `tddy-tools --session-file <session_dir>/session.json` and reaches its session from any `cwd` (including outside the worktree) with zero `TDDY_*` in the agent's environment
- [ ] A stale or live `.tddy/session.json` planted in a repository or parent directory is completely ignored by `tddy-tools` (`find_session_pointer` is deleted)
- [ ] `tddy-agent-backend`, `tddy-agent-launch`, `tddy-session-split`, `tddy-session-lifecycle`, `tddy-tools`, and `tddy-tools-cli` tests pass

## References

### Affected Features (Complete List)
- [Claude CLI Session](../claude-cli-session.md)
- [Cursor CLI Session](../cursor-cli-session.md)
- [Session Agent Roster](../session-agent-roster.md)
- [Managed Codebase Workflow](../../coder/managed-codebase-workflow.md)
- [Session Notifications](../session-notifications.md)

### Related Documentation
- [tddy-tools session resolution](../../../../packages/tddy-tools/docs/session-resolution.md)
- [tddy-agent-backend architecture](../../../../packages/tddy-agent-backend/docs/architecture.md)
- [2026-11-07 session pointer ownership](../../../dev/changesets/2026-11-07-session-pointer-ownership.md)
