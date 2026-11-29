# 2026-11-30 — The session start deadline still cuts a long remote clone short

**Category:** Future enhancement
**Source:** `fix/remote-clone-deadline` (remote clone/fetch run under `REMOTE_GIT_TRANSFER_DEADLINE`)

A remote (SSH / Coder target) start clones the project on the target when it has no clone yet. That
clone and the fetch after it now run under `tddy_git::REMOTE_GIT_TRANSFER_DEADLINE` (4 h), and the
wrap around the whole remote worktree setup (`remote_setup_budget` in
`packages/tddy-agent-launch/src/cli_session_worktree.rs`) is never shorter than it.

The **whole start**, though, still runs under `StartDeadline::new(config.session_start_timeout())`
(`packages/tddy-agent-launch/src/svc_start_session_core.rs`), and `session_start_timeout_secs`
defaults to **600 s**. A first clone of a big repository that takes longer than ten minutes is
therefore still cancelled — now with `DEADLINE_EXCEEDED` naming the worktree step rather than the
shell's one-minute timeout, but cancelled.

**Why deferred:** the start deadline is every start's hang detector, local and remote alike. Raising
its default to hours, or exempting one step from it, changes what every start promises its caller,
and that is a product decision rather than part of the clone-deadline fix. An operator who needs a
long first clone today raises `session_start_timeout_secs` in the daemon config.

**Options:**

- Let the worktree step of a remote start run outside the start deadline, reporting progress while
  the clone runs (the start already streams `remote_call` events).
- Clone ahead of the start (e.g. when a target is attached to a project), so a start only fetches.
