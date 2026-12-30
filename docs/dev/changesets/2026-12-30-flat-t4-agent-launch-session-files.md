# Agent launch reaches session files through their api (#flat-t4 22)

`tddy-agent-launch` builds against `//packages/tddy-session-files/api` alone (flat-dependencies row P28).

- `AttachmentProgressSink`, `AttachmentMaterialization` and `TARGET_ATTACHMENTS_DIR` moved to
  `tddy_session_files::api`; every caller imports them from there.
- A new port, `LaunchSessionFiles` (materialize attachments, context-doc listing, context globs), is
  implemented by `tddy_session_files::launch_session_files::HostSessionFiles` and injected by
  `tddy-session-lifecycle` as `LaunchSessions::session_files`. This replaces the interim construction of
  `SessionContextDocsOn` in the session listing.
- `AttachmentProgressSink::worktree_ready` takes the base commit and how far behind it is, not
  `CutBase`, so the api needs no worktree implementation.
- `tddy_session_split::attached_initial_prompt` takes the materialized attachments and is synchronous;
  its callers materialize first.
- Agent launch lists a session's attachment files with the `tddy-workflow` and `tddy-fs-contract`
  functions the listing is composed of.
