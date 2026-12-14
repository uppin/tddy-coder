# 2026-12-13 — Serve the install and probe RPCs

**Type:** Feature

`HostServiceImpl` serves `InstallHostLaunchScripts` and
`ProbeHostLaunchScripts` through `HostRosterPort`, with peer routing by
`daemon_instance_id` like the other roster RPCs. `NoHostRoster` refuses both
`FAILED_PRECONDITION`. State B lives in [host-service.md](../host-service.md)
§ Hosts roster. Covered by `tests/host_roster_rpc_acceptance.rs` (install and
probe asked and answered through the port, install carries the probe output,
probe answers output alone, no-roster refusal).

Cross-package record:
[`2026-12-13-host-launch-install-probe`](../../../../docs/dev/changesets/2026-12-13-host-launch-install-probe.md).
