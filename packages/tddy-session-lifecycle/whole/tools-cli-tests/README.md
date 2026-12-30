# tddy-session-lifecycle-whole-tools-cli-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-session-lifecycle` that need a
module a deep module may not depend on, so `tddy-session-lifecycle` itself carries none of these edges:

- `cli_spec_features_acceptance.rs` runs `tddy-tools submit` from a stub agent's shell, so it stages
  the real `tddy-tools` binary (`tddy-tools-cli`, a wiring node). It shares the daemon fixtures of
  `tddy-session-lifecycle/tests/` through `#[path]`.
- `tool_session_host_socket.rs` wires `tddy-coder`'s `ToolHostHandlers` onto a session host.
- `session_sync_livekit_acceptance.rs` mirrors a session worktree through `tddy-session-sync` over a
  LiveKit room (left out of Bazel: it starts a Docker LiveKit server).
- `terminal_session_usage_acceptance.rs` installs the real accounting of `tddy-usage` on a session host
  and reads a session's usage stream.
