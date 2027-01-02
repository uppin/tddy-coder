# 2027-01-01 — Monitors read a followed Coder-target session's item state

**Type:** Feature

`#queue-truth` 5/12. `queue_state_sync::TargetMonitors` keeps one reconciler per followed target session,
run every 15 s and on each notification of the session; `RemoteShellTargetFiles` reads the state file and the
hook log's size in one bounded command each over the session's remote shell; `HookFeedProgress` is the
follower's delivered offset; `LoggedFeedAnnouncer` logs a stall and its end (the operator notification is the
hook relay's). Composed by `tddy-daemon`'s `queue_sync/target_state.rs`.
