# tddy-sandbox-darwin-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-sandbox-darwin` that drive
`tddy-session-tool-client`'s real transport implementation over the socket the jail is given, so
`tddy-sandbox-darwin` itself carries no edge to it (`T24` cut):

- `sandbox_runner_acceptance.rs` runs the in-jail runner and dispatches a session tool call through
  the real in-session client.
- `seatbelt_confinement_acceptance.rs` materialises real copies into the jail and probes real exec
  reads through the sandbox's host effects. It is macOS seatbelt, nonhermetic.
