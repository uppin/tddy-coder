# 2026-12-13 — Serve the host launch script RPCs

**Type:** Feature

`HostServiceImpl` serves `PutHostLaunchScript`, `GetHostLaunchScripts` and
`GetHostLaunchScriptExample` through `HostRosterPort`, with peer routing by
`daemon_instance_id` like the other roster RPCs. `NoHostRoster` refuses all
three `FAILED_PRECONDITION`. State B lives in [host-service.md](../host-service.md)
§ Hosts roster. Covered by `tests/host_roster_rpc_acceptance.rs` (port asked
and answered, empty set, example with kind, no-roster refusal).

Cross-package record:
[`2026-12-13-host-launch-script-store`](../../../../docs/dev/changesets/2026-12-13-host-launch-script-store.md).
