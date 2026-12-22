# 2026-12-21 — On a supervised host, an agent clone's worktree creation and mirror sync run git as the daemon

**Category:** Known defect · **Open question for the operator**
**Source:** the in-process spawn audit for the supervised mint fix (`fix/mint-conversation-as-session-user`)

## What happens

On a supervised host, `tddy-supervisor` runs `tddy-daemon` as an unprivileged account of its own.
Every process the daemon starts for a user session should be spawned by the supervisor, as that
user. One start-adjacent path still runs git inside the daemon, in the user's repository (cancelled
start worktree removal now routes through `delete_session_directory_as_user` → `OsUserShell`):

- **Agent clone start.** [`start_agent_clone_session_on`](../../../packages/tddy-session-split/src/workspace_session.rs)
  runs `git worktree add --detach <session dir>/clone-<id> HEAD` in the project's repository with
  `std::process::Command`. Only the repository-existence check goes through the user's shell.

Run as the daemon's account in another user's repository, git refuses with *"detected dubious
ownership"*, and the daemon cannot write the repository's `.git/worktrees`.

## Why this is not a plain reroute — open question

The agent clone's checkout lives **inside the session directory**, and on a supervised host the
sessions base is the daemon's own data directory (`sessions_base_for_user` returns `tddy_data_dir`),
owned by the daemon's account. If git ran as the user, it could not create a directory there, so
the clone needs a layout decision first:

- **(a)** put the clone under the project's `.worktrees`, as CLI session worktrees are, owned by the
  user; or
- **(b)** have the supervisor make a user-owned directory for it under the session directory.

**Question for the operator:** which layout should a supervised agent clone use, (a) or (b)?

Either way, **the mirror sync that fills the clone from the facilitating session's WIP must also
run as the user**, since it writes that checkout.

## Expected

On a supervised host, the agent clone's `git worktree add` and the mirror sync's writes run as
the session's user through the supervisor (`OsUserShell`), in a location that user owns.
