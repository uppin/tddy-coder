# 2026-12-09 — A peer daemon that predates the disk probe lists as an older daemon, never unreachable

**Type:** Bug Fix

A daemon-kind roster entry whose daemon's build predates the roster's disk probe —
`GetHostDisk` landed with #1123 on 2026-12-05; udoo's installed daemon was the Dec 4
build — showed "unreachable — NOT_FOUND: Unknown method: GetHostDisk". The daemon
answers; its generated dispatch just refuses the method it was not built with, and the
roster's disk probe mapped every failure to `Reachability::Unreachable`.

- **tddy-host-roster** — the disk ports (`DiskProbe`, `DaemonDiskSource`) now fail with a
  typed `DiskProbeFailure` (`Unreachable(String)` / `OlderDaemon`); `peer_disk_failure`
  tells the generated dispatch's `Unknown method: <method>` NOT_FOUND — an older daemon,
  there and answering — apart from every other refusal, which stays the host's
  unreachable reason in the status's words. `RosterHostView.disk` became a `DiskReading`
  (`Measured` / `NeedsNewerDaemon` / `NotMeasured`); a `NeedsNewerDaemon` host keeps its
  reachability. See
  `packages/tddy-host-roster/docs/changesets/2026-12-09-daemon-host-roster-older-peer.md`.
- **tddy-service** — `host.proto` `RosterHost` gains `disk_needs_newer_daemon`; the
  generated `host_pb.ts` in `tddy-client-web` and `tddy-rust-typescript-tests`
  regenerated.
- **tddy-daemon** — `RosterDaemonDisk::disk_of` returns the typed failure; the local
  measurement and the peer forward are unchanged, the status classification lives in the
  roster crate.
- **tddy-daemon-rpc** — the host tools' JSON carries `disk_needs_newer_daemon` instead of
  a disk block for an older daemon.
- **tddy-workqueue-web** — the row shows "older daemon — update it to see disk"
  (`hosts-roster-row-<id>-disk-older-daemon`) where a disk reading would sit, and the
  state chip never reads unreachable for it. See
  `packages/tddy-workqueue-web/docs/changesets/2026-12-09-daemon-host-roster-older-peer.md`.

Decisions worth finding later: the compatibility message is an explicit state, not a
fallback — the roster never guesses a disk value for a daemon it cannot ask, and the
state heals itself (the probe after the daemon is updated measures again). A NOT_FOUND
that names no unknown method is still an unreachable host.
