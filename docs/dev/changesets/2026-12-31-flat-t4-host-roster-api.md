# 2026-12-31 — Agent launch and the host tools use the hosts roster's api

**Type:** Refactor (#1656, `#flat-t4` n53)

- `tddy-host-roster` has an api (`tddy-host-roster:api`): the roster's values, `SessionHostsRoster` and
  `CachedLaunchScripts`. The keys and hashes of launch scripts, the `tddy-tools` shim and the example
  scripts are the new library `tddy-host-roster/scripts`.
- `tddy-daemon-rpc` serves the host tools over `SessionHostsRoster`, and `tddy-agent-launch` decides how a
  target is launched over `CachedLaunchScripts`. Neither names `tddy-host-roster`. Rows P18 and P137 are cut.
- A session host is given the scripts with `DaemonSessionHost::with_launch_scripts`, which the daemon
  runtime installs. A start or resume on a target that has to read them on a host given none is refused
  with `this session host was given no launch scripts`. A local launch, and one with `legacy_connect`, is
  not refused by the launch gate.
- `tests/host_tools_acceptance.rs` moved from `tddy-daemon-rpc` to its `whole/worktree-tests`.
- No behaviour changes in a daemon.
