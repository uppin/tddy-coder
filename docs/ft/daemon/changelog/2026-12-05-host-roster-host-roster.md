# 2026-12-05 — A session keeps a hosts roster with live state and free disk

- Every session has a **Hosts roster**: the hosts it works with. Entries are
  **automatic** — the session's own host, the hosts of sessions it spawned
  (`orchestrator_session_id`) and the hosts of sessions bound to its work-queue items —
  computed live, or **manual**, added by hand from the known and derived hosts.
- **Any** entry can be removed. A removed automatic entry never returns on its own;
  adding it by hand is the only way back, and then it reads as manual. Manual entries and
  removed ids persist in `host-roster.yaml` in the session dir.
- Each entry shows live state: reachable or not (with the reason), the lifecycle power
  state and scheduled shutdown, the running lifecycle task when one runs, and the host's
  free disk (free / total / low, with the time it was measured; a stopped host keeps its
  last value). State refreshes every 30 s, every 5 s while a lifecycle task runs, and
  disk is measured at most every 5 min.
- `HostService` serves `ListHostRoster`, `WatchHostRoster` (snapshot, then the whole
  roster on every change), `AddRosterHost` and `RemoveRosterHost` from the daemon holding
  the session, and `GetHostDisk` from the daemon it names. Only the session's owner may
  change its roster.

(#1123, `#host-roster` 4/10)
