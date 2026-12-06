# 2026-12-06 — Wiring the orchestrator host tools

**Type:** Feature

The `tddy-daemon` half of `#host-roster` 9/10 ([#1128](https://github.com/uppin/tddy-coder/pull/1128)) — wiring only.

- `host_roster_wiring.rs` — `WiredHostRoster` now also carries the `lifecycles` the
  roster was wired with (the Coder/VM resolver over the shared credential source), so
  the host tools resolve a host's start, stop and scheduled shutdown through the same
  resolver the roster probes state with.
- `runtime/mount_host.rs` — `Served` carries those lifecycles beside the roster.
- `runtime/mount.rs` — beside the task tools' attach, the composition root attaches the
  host tools: `HostToolSources` over `served.host_roster`, the wired lifecycles and the
  hosted task registry, via `RpcHandlers::attach_host_tools`.
