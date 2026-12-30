# Follow-ups of the as-user process port (#1599)

## A Telegram start asks `gh` without the supervisor

`packages/tddy-daemon/src/runtime/telegram_ports.rs` builds its `GithubCli` over
`BackendUserRunner::new(SpawnBackendChoice::ForkedWorker, ..)`. On a supervised host, a Local gh
session started from Telegram therefore asks `gh` as an unprivileged daemon forks it, which cannot
become another user. Passing the daemon's own runner (the one `mount_host.rs` builds) closes it.

## `cli_session_worktree.rs` grew by 3 lines

654 to 657 production lines, rustfmt reflow only. The split stays the one its
[record](../../../packages/tddy-agent-launch/docs/code-issues/oversized-file-cli-session-worktree.md) names.
