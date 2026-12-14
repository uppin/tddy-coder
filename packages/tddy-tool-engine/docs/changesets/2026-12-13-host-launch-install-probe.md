# 2026-12-13 — Install and probe tools in the engine

**Type:** Feature

`host_tools.rs` grows `InstallHostLaunchScripts` and `ProbeHostLaunchScripts`:
definitions, `HOST_TOOL_NAMES` (nine to eleven), `HostToolPort` methods
defaulting to the no-hosts refusal, and dispatch with the `host_id` argument
check that refuses before the port is asked. The install and probe refusal
tests pin the missing-host refusal without reaching a port.

Cross-package record:
[`2026-12-13-host-launch-install-probe`](../../../../docs/dev/changesets/2026-12-13-host-launch-install-probe.md).
