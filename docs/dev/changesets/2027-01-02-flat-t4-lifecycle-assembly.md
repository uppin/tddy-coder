# flat-t4 39b: the session host is given its git, framing and ssh shells

Rows P528, P531 and P299 of the flat-dependency allowlist are gone. `tddy-session-lifecycle` takes `HostAssembly`, a contract, in
`DaemonSessionHost::new`, and its OpenSSH shells through `with_ssh_shells`; `tddy-daemon` chooses the implementations. The daemon
behaves as before. Detail: [the package entry](../../../packages/tddy-session-lifecycle/docs/changesets/2027-01-02-host-assembly.md).

## Decisions

- One value in place of `sandbox_ports`, so each of the call sites changes one expression. The value is in a contract and its fixture
  in a library for tests, at the cost of two small packages.
- `user_dirs` is left out of the value: `UserDirs` is a trait of an interface, which a contract may not name. The node that cuts P289
  takes it.
- The ssh shells are a builder, since `SshShells` is in `tddy-remote-shell/api`. A missing one is an error in the tool's answer.
- `AShellOfThisMachine` is in `testing/`, not a private helper of one support file: unit tests of `queue_state_sync` need it too.
- Newly over the file budget, recorded and not split: `local_exec_tools.rs`, `coding_agent_launcher.rs`.
