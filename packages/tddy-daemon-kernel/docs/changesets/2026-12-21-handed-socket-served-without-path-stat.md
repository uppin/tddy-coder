# 2026-12-21 — A handed-over per-user socket is served without stat-ing its path
**Type:** Fix

After #1286 got the supervisor's per-user socket adopted on a supervised Linux host, every session
start of that user failed with *"stat the bound socket: Permission denied (os error 13)"*
(`radxa-cm5-io`). `AgentToolSockets::ensure_bound_blocking_on` stat-ed the socket's path to record
its `(dev, ino)`, and the daemon's account may not search the user's `0700` directory. A second
`ensure_bound` failed the same stat in its "intact" check and dropped the server. The inherited slot
was already taken, so every later start of the user was refused as *"gone or no longer accepting"*.
One start calls `ensure_bound` twice (host-session registration, then the agent-tool socket), so
both errors happened within a single start.

- `BoundServer`'s `identity` and `bound_here` became `file: ServedFile`. `BoundHere { identity }` is
  a socket this daemon bound: its path check, and removal on `stop_serving`, are exactly as before.
  `Handed` is a socket the supervisor made: its path is never stat-ed, it is still served while its
  serve task is alive, and it is never removed here.
- What is given up: a handed file deleted under a live listener is not noticed. The daemon could
  not stat it, nor recreate it, before this change either. Only restarting the supervisor does.
- Audited, with no other daemon-side stat of the per-user path or directory. `HostSessionSockets`
  stats only a socket it binds itself (unsupervised); a binary daemon serves host sessions on the
  merged per-user socket. `owner_socket::vet_on` already falls back to `fstat` on `EACCES`. The
  callers of `ensure_bound` only pass the path on.

Tests (`agent_tool_sockets_tests.rs`):
- `a_handed_over_socket_is_served_though_the_daemon_may_not_stat_its_path` and
  `a_second_session_is_served_the_handed_over_socket_the_daemon_may_not_stat` run on a fake fs that
  refuses stats in the socket's directory, on every platform. Red reproduced both radxa errors word
  for word.
- `a_users_socket_whose_file_was_removed_is_bound_afresh_for_the_next_session` guards the strict
  path check for a socket this daemon bound.
- `a_daemon_that_cannot_search_the_users_directory::{is_served_the_users_handed_socket_on_the_first_session, …_on_a_second_session}`
  are root-only and Linux-only: a real `0700` directory of `nobody`'s, entered with the `daemon`
  account's `setfsuid`. Red gave *"Permission denied (os error 13)"*.

All were run red then green in a local `rust:1.94-bookworm` container: 24/24 `agent_tool_sockets`
tests as root, and 30/30 `agent_tool_sockets` + `owner_socket` tests unprivileged. CI runs
unprivileged, so it skips the root-only pair.
