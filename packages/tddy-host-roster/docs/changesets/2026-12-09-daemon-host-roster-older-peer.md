# 2026-12-09 — A peer daemon that predates the disk probe lists as an older daemon, never unreachable

**Type:** Bug Fix

The disk ports (`DiskProbe`, `DaemonDiskSource`) now fail with a typed
`DiskProbeFailure` instead of a `String`: `Unreachable(String)` is the probe's old
refusal, and `OlderDaemon` is the one refusal that is not an unreachable host — a daemon
that answered `NOT_FOUND: Unknown method: GetHostDisk` from its generated dispatch,
because its build predates the method (`#host-roster` 4/10, #1123).
`peer_disk_failure` (in `disk.rs`, unit-tested) makes that call from a peer's `Status`:
`Code::NotFound` whose message starts with `Unknown method:` is an older daemon; every
other status — and every NOT_FOUND about something else — stays the host's unreachable
reason in the status's own words.

`RosterHostView.disk` became a `DiskReading`: `Measured(HostDisk)`, `NeedsNewerDaemon`
(the older-daemon state) and `NotMeasured`. `probe_disk` keeps a `NeedsNewerDaemon` host
as reachable as its state probe found it — the older-daemon answer never marks the host
unreachable, and the attempt still stamps the disk cadence so a peer that never learns
the method does not spin the probe. `RosterPort` maps `NeedsNewerDaemon` to the proto's
new `RosterHost.disk_needs_newer_daemon` with no disk block.
