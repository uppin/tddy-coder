# tddy-daemon-rpc-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-daemon-rpc` that drive
`tddy-session-tool-client`'s real transport implementation against the daemon RPC handlers, so
`tddy-daemon-rpc` itself depends only on `//packages/tddy-session-tool-client/api` and carries no
edge to `tddy-session-tool-client`'s implementation (`P147` cut):

- `approval_round_trip_through_the_tool_client.rs` drives `request_approval_via_rpc_transport`
  against an in-process `ExecToolService`.
- `remote_codebase_clone_placement_acceptance.rs` drives `conversation_worktree` and
  `diff_conversation_worktree` over the daemon's `/rpc` HTTP relay to a codebase host. `-in-jail-conversation-acceptance` drives an in-jail `tddy-sandbox-runner --stdio` and the
  daemon's conversation RPCs through the jail's tool-IPC socket: it needs the sandbox
  implementation (`SandboxHandle`, the egress-log diagnostics) and a real Seatbelt jail, which
  `tddy-daemon-rpc` itself may not depend on (`T62` cut).
- `roster_stream_over_daemon_http_integration.rs` follows the daemon's session-agent roster through
  discovery's follower, with the `SessionToolFacilitatingDaemon` that `tddy-tools` installs.
- `sandboxed_codebase_seatbelt_acceptance.rs`, `workspace_tool_sandbox_seatbelt_acceptance.rs`,
  `sandboxed_codebase_lifecycle_exec_tool_acceptance.rs` and
  `sandboxed_codebase_placement_exec_tool_acceptance.rs` start a real workspace jail, so they install
  the platform sandbox backend from `tddy-daemon-sandbox-whole`.
