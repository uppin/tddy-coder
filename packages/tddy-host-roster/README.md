# tddy-host-roster

A session's **hosts roster**: the hosts it works with, and what each is doing.

- **Automatic entries** — the session's own host, the hosts of the sessions it spawned
  (`orchestrator_session_id`) and of the sessions bound to its work items (an agent or codebase daemon,
  or the SSH / Coder target a session runs on). Computed from the sessions dir every time; never stale.
- **Manual entries** — hosts added by hand, kept in `host-roster.yaml` in the session's dir with the ids
  of removed entries. Any entry can be removed; a removed automatic entry never comes back on its own.
- **Live view** — per entry: reachability, the lifecycle state and scheduled shutdown
  (`tddy-host-service::host_lifecycle`), the running start/stop task (through the `Tasks` port, by `host` label) and
  free disk (local `df`, `GetHostDisk` of another daemon, or `df -Pk ~` over the host's remote shell).
  A daemon that answers it does not know the disk method — its build predates the probe — stays
  reachable, with the explicit older-daemon disk state.
- **Poller** — 30 s per watched host, 5 s while a lifecycle task runs, immediately after a change.

Callers that are not wiring name `tddy-host-roster:api` (`api/`): the roster's values,
`SessionHostsRoster` (which `HostRoster` implements and the host tools work) and `CachedLaunchScripts`
(which `LaunchScriptStore` implements and a launch on a target reads). What is computed from text alone
(the keys and hashes of scripts, the shim, the example scripts) is the library `scripts/`
(`tddy-host-roster-scripts`).

The `tddy-tools` shim installed on a target (`scripts/src/shim_script.sh`) hands `git-ssh` to the next `tddy-tools`
on the target's `PATH` (skipping its own directory) and fails readably when none is installed, so an
agent's git on a target settles its key through the real wrapper.

`RosterPort` implements `tddy_host_service::host_roster_port::HostRosterPort`, which `HostService`
serves the roster RPCs through.

Feature: [PRD-2026-12-04-host-roster-host-roster](../../docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md)
