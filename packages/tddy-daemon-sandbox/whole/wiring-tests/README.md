# tddy-daemon-sandbox-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-daemon-sandbox` that need a
module it may not depend on, so `tddy-daemon-sandbox` itself carries none of these edges: the
platform sandbox backend (installed from `whole/`) that every test spawning a real jail needs,
`tddy-session-tool-client`'s real transport implementation, and `tddy-sandbox-runner`'s
`RunnerHostRelay`, which the library names only as a port (`P161` cut).

- `sandbox_session_stdio_acceptance.rs` spawns a jailed session over `--stdio` and dispatches a tool
  call from the host through the jail's tool-IPC socket.
- `sandbox_stdio_seatbelt_acceptance.rs` drives the stdio relay through a Seatbelt jail.
- `action_sandbox_acceptance.rs` runs sandboxed actions on the host's backend.
- `declared_tools_workspace_jail_acceptance.rs` provisions a workspace jail with its declared tools.
- `sandbox_runner_spawn_smoke.rs` and `sandbox_runner_inspect.rs` spawn the runner under Seatbelt.
- `action_sandbox_acceptance.rs`, `declared_tools_workspace_jail_acceptance.rs`,
  `sandbox_runner_spawn_smoke.rs`, `tool_egress_allowlist_acceptance.rs` and
  `dial_and_bridge_acceptance.rs` install the runner's relay before they reach a jail.
