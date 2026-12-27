# 2026-12-26 — The lib tests can run in parallel

**Type:** Bug fix (tests)

`PermissionServer` reads the process environment, and `github_create_pull_request_returns_the_session_hosts_refusal_to_the_agent`
sets `TDDY_SOCKET` and `TDDY_TOOLS_TEST_ALLOW_SOCKET` while it runs. In a parallel run
`spawn_conversation_errors_when_tddy_socket_is_unset` could read them and fail. Every test that builds a
`PermissionServer` is now `#[serial]`.

Every test that publishes on the agent roster takes its revision from one counter (`crate::next_roster_rev`): the
roster drops a snapshot older than the one it holds, so a fixed revision depended on the order of the tests.
