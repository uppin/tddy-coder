# 2026-11-30 — The activity service asks whether anything watches

**Type:** Feature

`DaemonSessionHost` carries the handle its notification relay is installed into
(`notification_relay_handle`), shared with the exec-tool handler that starts the relay, and builds
the activity service's new `WantsSessionActivity` port from it and its session watches:
`SessionsAWatchOrFollowAsksFor` answers true when a follow interest asks for the session's
`activity`, or when a live watch of the project asks for the kind on the session — resolved through
the session's changeset's orchestrator for `started_by_me` watches, read only once something asks.
The hook path and the transcript-follower path publish a tool call's end through it, so an
unwatched session's calls are recorded nowhere.
