# 2026-12-05 — A Coder workspace host advertises its lifecycle and starts or stops as a task

**Type:** Feature

The third node of the `#host-roster` streak ([#1122](https://github.com/uppin/tddy-coder/pull/1122)).

- **host lifecycle port** (`src/host_lifecycle.rs`) — `HostLifecycleCapabilities` (`NONE`,
  `START_STOP`), `HostPower`, `HostLifecycleState`, `LifecycleOp`, `HostLifecycleError`,
  `StartedTask`, the `HostLifecycle` trait (schedule operations refuse `Unsupported` by
  default), `HostLifecycleResolver`, `HostLifecycles` (dispatch on the host id's kind
  segment, extra kinds via `with_kind_provider`), `NoLifecycle` for daemon and SSH hosts,
  `HOST_START_TASK_KIND` / `HOST_STOP_TASK_KIND`, `host_kind_of`, `parent_instance_of`.
- **Coder provider** (`src/coder_lifecycle.rs`, `src/coder_rest.rs`) — `CoderRestClient`
  reads one workspace over REST (`CoderWorkspaceApi` is the tested seam); `coder_power_of`
  maps build status/transition to power, and the build deadline is the scheduled shutdown
  only while running. Start/stop spawn kept, `host`-labelled `LoggedProcess` tasks running
  `coder start` / `coder stop -y` with only `PATH`, `HOME`, `CODER_URL` and
  `CODER_SESSION_TOKEN` in the child environment, refusing `NotApplicable` when the
  workspace is already in the target state. `CoderLifecycleKind` resolves Coder ids with
  the subject's credentials for the id's account.
- **RPCs** (`src/service/host_lifecycle.rs`, `host.proto`) — `GetHostLifecycle`,
  `StartHost`, `StopHost`, routed to the host's parent daemon before authentication;
  refusals map to `FAILED_PRECONDITION` / `NOT_FOUND` / `UNAVAILABLE` /
  `PERMISSION_DENIED` with the reason in the message.
- **Daemon wiring** — `wire_coder` mounts `HostLifecycles` (Coder kind over
  `CoderRestClient`, the `coder` CLI on PATH) and the session host's shared
  `TaskRegistry` into `HostServiceImpl`.

Tests: `tests/coder_lifecycle_acceptance.rs` (provider through a fake `CoderWorkspaceApi`
and a stub `coder` script), `tests/host_lifecycle_rpc_acceptance.rs` (handlers in-process,
peer forwarding through an in-memory `PeerForwarder`), and unit tests for `coder_power_of`
and `workspace_detail_of`. Two functions over the 60-line budget were split before wrap
(`rfc3339_to_unix_ms`, `run_op`); pre-existing code-issue records in this package name
symbols this change did not touch and are unchanged.
