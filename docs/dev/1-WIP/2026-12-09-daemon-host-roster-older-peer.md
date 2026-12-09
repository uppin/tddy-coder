# Changeset: a peer daemon that predates the disk probe lists as an older daemon, never unreachable

**Date**: 2026-12-09
**Status**: 🚧 In Progress
**Type**: Bug fix
**Complexity**: 2 — one typed failure through an existing port, one proto field, one row state

## Summary

A daemon-kind roster entry whose daemon's build predates the roster's disk probe showed
"unreachable — NOT_FOUND: Unknown method: GetHostDisk". The daemon answers — it is there, its
generated dispatch just refuses the method it was not built with — so "unreachable" is a lie about
the one thing an operator acts on. The roster now tells the two refusals apart: the generated
dispatch's `Unknown method: <method>` NOT_FOUND is an explicit older-daemon disk state ("older
daemon — update it to see disk") with the host still reachable; every other refusal stays the
host's unreachable reason, in the status's words.

## Root cause

`GetHostDisk` (and the whole hosts roster) landed 2026-12-05 (#1123, `#host-roster` 4/10). udoo's
installed daemon is the Dec 4 07:59 build, so a roster served by a newer daemon that forwards
`GetHostDisk` to udoo gets `NOT_FOUND: Unknown method: GetHostDisk` from the peer's generated
dispatch, and the disk probe mapped every failure to `Reachability::Unreachable`.

## Affected Packages

- **tddy-host-roster**: `DiskProbeFailure` (`Unreachable(String)` / `OlderDaemon`) on the
  `DiskProbe` and `DaemonDiskSource` ports; `peer_disk_failure` classifies a peer status;
  `RosterHostView.disk` becomes a `DiskReading` (`Measured` / `NeedsNewerDaemon` / `NotMeasured`)
  and `probe_disk` keeps an older-daemon host reachable.
- **tddy-service**: `host.proto` `RosterHost` gains `disk_needs_newer_daemon`.
- **tddy-daemon**: `RosterDaemonDisk::disk_of` returns the typed failure (classification lives in
  the roster crate).
- **tddy-daemon-rpc**: the host tools' JSON carries `disk_needs_newer_daemon`.
- **tddy-client-web** / **tddy-rust-typescript-tests**: regenerated `host_pb.ts`.
- **tddy-workqueue-web**: the row shows "older daemon — update it to see disk" at the disk's
  place, and the state chip never reads unreachable for it.

## Acceptance

- A daemon host (local or peer) lists as reachable with its free disk.
- A peer that answers `Unknown method: GetHostDisk` lists as reachable with the explicit
  older-daemon disk state — never unreachable.
- Any other peer refusal stays the host's unreachable reason.
