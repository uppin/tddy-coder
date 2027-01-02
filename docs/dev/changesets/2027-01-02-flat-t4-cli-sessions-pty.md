# flat-t4 46b: CLI sessions are given what opens their terminals

Row P434 of the flat-dependency allowlist is gone. `CliSessionManager` takes a `PtySpawner`, from a
new contract `tddy-pty/contract`; `HostAssembly` carries it, and `tddy-daemon` and
`tddy-session-driver` choose `NativePtySpawner`. Tests take `tddy-pty/testing`. The daemon behaves as
before and no RPC changes. Detail: [the package entry](../../../packages/tddy-cli-sessions/docs/changesets/2027-01-02-injected-pty-spawner.md).

## Decisions

- The tests get a fixture and their suites do not move. The alternative was moving about 75 suites to
  wiring parts. The fixture repeats a small pump, and a fault in the real one shows only in the wiring
  suites and in `tddy-pty/tests`.
- The port is in a contract because a library for tests and `tddy-session-lifecycle/contract` may
  depend on libraries and contracts only.
- The host installs the spawner; `CliSessionManager::new` keeps its signature.
- The lifecycle test assembly keeps the test spawner everywhere: no host suite adopts a terminal.
