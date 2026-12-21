# 2026-12-21 — A supervised start runs as the session's user, end to end
**Type:** Fix

After #1287, a Cursor start on a supervised host (`radxa-cm5-io`) failed before its agent existed:
*"cursor could not mint its conversation with cursor-create-chat: `/home/mantas/.local/bin/agent
create-chat` could not be run in <worktree>: Permission denied (os error 13)"*. `start_conversation`
spawned the agent's binary inside the daemon, as the daemon's account, which cannot search the
user's `0700` home — and would have minted the chat under the wrong identity if it could.

On a supervised host the supervisor spawns every process run for a user session, as that user. An
audit of the start, resume and tab paths found three more daemon-side steps on the start path; all
four now go through the session user's shell (`session_user_shell` → `OsUserShell` → the
supervisor):

- **Mint** — `ConversationStart::as_user`; `AgentAsUser` runs the resolved binary in the worktree
  with the user's `HOME`/`USER`/`LOGNAME` (`env -i`), through `mint_on_target`. Host and sandboxed
  start and resume pass it.
- **Hooks prep** — `prepare_worktree_for_session_hooks(…, as_user)`: `git rev-parse` and the
  `info/exclude` write.
- **Slot files** — `write_slot_files_on_target(…, as_user)` writes `.cursor/*.json` / the Claude
  settings; `plan_host_pty` no longer writes them as the daemon.
- **Cancelled start** — `CutBranch::delete` (now `async`) runs `git show-ref` / `branch -D`.

Guard: `tests/user_session_spawn_guard.rs` fails on a new local process or user-less mint in this
crate's production code that its allow-list does not explain, and on a stale allowance. Left open,
each in `docs/dev/todo/`: tabs (the next PR), the agent clone's layout and the cancel path's worktree
removal (operator question), the close path's git, the target-tab transport client's identity
(operator question), and `OsUserShell::interactive`'s `sudo`.

Tests: `cli_agent_steps_tests.rs` (mint through the user's shell, in the worktree, with the user's
HOME; slot files written by the user), `session_hooks_worktree/tests.rs`, `start_cut_branch.rs`
(delete and an already-absent branch), the guard, and `tddy-spawn`'s
`os_user_shell_through_a_supervisor.rs` (a real supervisor relaying as another account, Linux root).
