# 2026-12-09 — An older daemon's roster row asks for an update instead of reading unreachable

**Type:** Bug Fix

A daemon-kind roster host whose daemon's build predates the roster's disk probe arrived
on the wire with `reachable: true`, no `disk` and the new `disk_needs_newer_daemon` —
and the row showed nothing where the disk would be, which is how the daemon's own
`NOT_FOUND: Unknown method: GetHostDisk` had been rendering as "unreachable" before the
daemon side told the two refusals apart.

`RosterHostRowView` gained `diskNeedsNewerDaemon` (`rosterRowViewOf` reads the proto
field). `HostsRosterRow` renders **"older daemon — update it to see disk"**
(`hosts-roster-row-<id>-disk-older-daemon`, with a title naming the probe the daemon
predates) where a disk reading would sit, while the state chip keeps showing the power
state — the host is there and answers, never unreachable. The Cypress acceptance suite
covers it beside the unreachable reason it must not collapse into.
