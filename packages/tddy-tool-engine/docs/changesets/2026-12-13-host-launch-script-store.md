# 2026-12-13 — Launch script host tools in the engine

**Type:** Feature

`host_tools.rs` grows `PutHostLaunchScript`, `GetHostLaunchScripts` and
`GetHostLaunchScriptExample`: definitions, `HOST_TOOL_NAMES` (six to nine),
`HostToolPort` methods defaulting to the no-hosts refusal, and dispatch with
`name`/`body` argument checks that refuse before the port is asked. The
unknown-tool arm answers an explicit error; the catalog in `read_only.rs`
lists the three new tools.

Cross-package record:
[`2026-12-13-host-launch-script-store`](../../../../docs/dev/changesets/2026-12-13-host-launch-script-store.md).
