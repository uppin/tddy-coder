# tddy-daemon-sandbox-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-daemon-sandbox` that drive
`tddy-session-tool-client`'s real transport implementation through a real jail, so
`tddy-daemon-sandbox` itself carries no edge to it (`T15` cut):

- `sandbox_session_stdio_acceptance.rs` spawns a jailed session over `--stdio` and dispatches a tool
  call from the host through the jail's tool-IPC socket.
- `sandbox_stdio_seatbelt_acceptance.rs` drives the stdio relay through a Seatbelt jail.
