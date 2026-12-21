# 2026-12-20 — Starts in the session list feed

**Type:** Feature

`session_list_starts` reads the caller's kept `start_session` tasks into `SessionStartEntry`s
(`StartLister`, `RegistryStartLister`, `start_entry_of`, `starts_still_becoming_sessions`) and
nudges the feed on registry events and on a running start's log, at most once a second per
start. The feed carries start state and answers it to watchers that ask with `include_starts`;
`session_start_dismiss` forgets a finished, unsuccessful start for its owner and refuses a
running, another user's or an unknown one. The wire and feed behaviour is
[tddy-service's watch-sessions.md](../../../tddy-service/docs/watch-sessions.md) § Starts in
the list. Cross-package record:
[start-tab list-starts](../../../../docs/dev/changesets/2026-12-20-start-tab-list-starts.md).
