# tddy-pty architecture

Transport-agnostic PTY spawn and I/O pump, in five parts.

- **`tddy-pty-contract`** (`contract/`, a contract) — `PtySpawnSpec`, `PtyEnvBase`, `PtyExitHook`,
  `PtyReady`, `AdoptedPtySpec`, the default terminal size, `ExitCodeInOutput`, `TERMINAL_VARIABLES`
  (the terminal a PTY child is told it runs in), `PtyRegistry` / `PtyControl` (a side table that stores
  the master handles an implementation puts in it and dispatches resize to them) and the `PtySpawner`
  port, which spawns a terminal or adopts one another process opened. It spawns nothing.
- **`tddy_pty_api`** (`api/`, `//packages/tddy-pty/api`) — the interface callers depend on: it
  re-exports the contract. The interface has its Bazel form alone, so a Cargo manifest names
  `tddy-pty`.
- **`tddy-pty-testing`** (`testing/`, a library for tests) — `a_pty_spawner()`, which runs a test's
  program on a real pseudo-terminal. It does not adopt.
- **`tddy-pty-terminal`** (`terminal/`, a library) — `strip_resize`, the codec of the in-band OSC
  resize sequence, and `terminal_writer`, which duplicates a PTY master's descriptor so that
  dropping the writer types nothing into the terminal. It keeps no state.
- **`tddy-pty`** — the pseudo-terminal and the pump: `PtyRuntime` (spawn and adopt) and
  `NativePtySpawner`, the `PtySpawner` over it. It re-exports both other parts at its own paths.

It has no notion of an OS user; the wrapper that applies one is `tddy-cli-sessions`' `pty_runtime`.
