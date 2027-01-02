# tddy-cli-sessions-whole-wiring-tests

Wiring tests (tests only) of `tddy-cli-sessions` that run its terminals on the real PTY pump,
`tddy-pty`'s `NativePtySpawner`: a terminal's exit hook, how an agent's end is announced, the
`main` terminal's recording, the child's environment and a brokered terminal. A deep module's own
tests may not depend on that implementation; the crate's other suites run on the
`tddy-pty-testing` fixture.
