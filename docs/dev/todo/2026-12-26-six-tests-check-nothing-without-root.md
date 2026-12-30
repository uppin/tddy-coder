# 2026-12-26 — Six tests check nothing without root, and pass

**Category:** Found by `#bazel-only-rust` 2/16; older than it
**Source:** [#1399](https://github.com/uppin/tddy-coder/pull/1399)

## What is wrong

These tests return at their first line unless the process is root. They print nothing, so a run reports them as passed.
No CI job runs them as root, under cargo or under Bazel:

- `packages/tddy-daemon-kernel/src/agent_tool_sockets_tests.rs`
  `is_served_the_users_handed_socket_on_the_first_session`,
  `is_served_the_users_handed_socket_on_a_second_session`
- `packages/tddy-daemon-kernel/src/owner_socket.rs`
  `a_handed_over_socket_whose_descriptor_is_its_users_is_adopted`,
  `a_handed_over_socket_whose_descriptor_is_roots_is_refused_though_its_path_is_the_users`
- `packages/tddy-supervisor/src/host_socket.rs`
  `the_listeners_descriptor_belongs_to_the_socket_user_not_to_the_supervisor`
- `packages/tddy-spawn/whole/wiring-tests/tests/os_user_shell_through_a_supervisor.rs`
  `a_supervised_daemons_command_runs_as_the_sessions_user_and_reaches_their_closed_home`

They guard who owns a user's socket and which user a command runs as. The runner's skip check does not see them: it
reads `SKIP:` lines, and only for a capability the caller names. The `host-root` capability does not cover them either;
it means the host's real `/proc` and root-owned paths, not a root process.

## Why deferred

It needs a capability of its own, a process that is root, and tests that create other accounts' files. That is new
behaviour of the runner and the workflow, not part of moving the existing capability tests.

## What would close it

Give them a capability that the `Bazel` check runs as root in a throwaway environment, and make each print `SKIP:` where
it returns early, so that a run that names the capability fails when one skips itself.
