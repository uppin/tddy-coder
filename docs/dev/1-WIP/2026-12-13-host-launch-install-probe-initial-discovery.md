# Initial discovery — host-launch install and probe (n2)

## Exploration 1 — whole work

See the whole-work conclusions. The roster already resolves a target shell:
`RosterShells` in `packages/tddy-daemon/src/host_roster_wiring.rs` maps an SSH
or Coder host id to a `RemoteShell` through the worktree target shells.

## Exploration 2 — node seams

- Install is one `RemoteShell::exec` per script body at most; bodies cross as
  the shell's stdin where the transport supports it, never as argv.
- Probe contract for every start script, including the embedded examples:
  `--probe` prints the tools and directories it needs and exits non-zero
  naming the first missing one. It starts nothing.
- Installed hash lives beside the cached hash on the host's script set, so a
  later put that changes the body makes installed and cached differ visibly.
