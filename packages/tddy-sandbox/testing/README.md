# tddy-sandbox-testing

Library for tests — the sandbox host-effect ports' one fixture: `a_sandbox_ports()` builds a
`SandboxPorts` whose materialiser, exec-read probe, context-dir builder and context-tree answer
what the real implementation answers on this host for the plans and worktrees a test builds (the
OS read baseline and the binary's enclosing directory, the copies, symlinks and secrets the plan
names, the allow-listed files of a simple worktree, the staleness markers of a re-sync). A suite
that asserts the real git-aware walk — travelling links, git-ignore withholding — names the real
implementation and lives in a wiring-tests package instead.
