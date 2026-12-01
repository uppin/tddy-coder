# 2026-11-30 — The watch handlers validate the activity filter; the relay ports answer the roster

**Type:** Feature

`CreateSessionWatch`'s handler reads the call's `activity` filter through
`ActivityFilter::from_json` — a `text` that is no regular expression refuses the watch, saying why —
and keeps it on the `WatchFilter`; a watch created over sessions on other hosts registers its
follows with `wants_activity`, and a renewal re-asks from the renewed watch's kinds. The watch
answer carries the filter back. `WaitSessionWatchEvents`' handler validates the wait's filter the
same way and puts it on the `StreamPick`. `DaemonRelayPorts` implements the relay's new
`on_roster` through the eligible-daemon routing, so a destination off the roster is waited out and
then reported instead of retried silently.
