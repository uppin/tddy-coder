# 2026-11-30 — `work_item_attach_file` can attach a session's uploads

**Type:** Feature

`work_item_attach_file` gains `upload_relative_path` (`<upload_id>/<file_name>`, a file a user
uploaded to a session) and `source_session_id` (the queue owner's own session when omitted, another
session of the queue's project otherwise). `upload_relative_path` names a session upload;
`artifact_relative_path` with a source session reads that session's artifacts, and alone keeps the
owner-artifact arm; `source_session_id` beside a `repo_file_path` — a repo file belongs to no
session — and any two-sources call are refused. The daemon runs the same project gate on both its
attach paths, so the tool and the RPC cannot drift.

Full record: [`docs/dev/changesets/2026-11-30-work-item-attach-session-files.md`](../../../../docs/dev/changesets/2026-11-30-work-item-attach-session-files.md).
