# 2026-12-13 — Host launch script RPCs

**Type:** Feature

`proto/host.proto` gains `HostLaunchScript` (name, body, SHA-256 hex,
`updated_unix_ms`) and three `HostService` RPCs: `PutHostLaunchScript`,
`GetHostLaunchScripts` and `GetHostLaunchScriptExample`. A host that is not on
the caller's roster is `NOT_FOUND` and nothing is stored.

Cross-package record:
[`2026-12-13-host-launch-script-store`](../../../../docs/dev/changesets/2026-12-13-host-launch-script-store.md).
