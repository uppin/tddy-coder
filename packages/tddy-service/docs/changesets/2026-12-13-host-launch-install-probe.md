# 2026-12-13 — Install and probe host launch script RPCs

**Type:** Feature

`proto/host.proto` gains `InstallHostLaunchScripts` and
`ProbeHostLaunchScripts` on `HostService`: the install answers the installed
`HostLaunchScript` rows with the probe's output, the probe answers the
probe's output alone. `HostLaunchScript` gains field 5, `installed_sha256` —
the hash of the copy installed on the host, empty when this exact body was
never installed there. A host with no cached scripts is `FAILED_PRECONDITION`
and nothing is written. The TypeScript `gen/host_pb.ts` twins are regenerated
for `tddy-client-web` and `tddy-rust-typescript-tests`.

Cross-package record:
[`2026-12-13-host-launch-install-probe`](../../../../docs/dev/changesets/2026-12-13-host-launch-install-probe.md).
