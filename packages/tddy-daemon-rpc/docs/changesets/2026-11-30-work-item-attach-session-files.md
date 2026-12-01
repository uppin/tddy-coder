# 2026-11-30 — `AttachWorkItemFile` reads a session's uploads and artifacts

**Type:** Feature

`WorkQueueFileSource.origin` gains `WorkQueueSessionFileRef session_file` — a session of the queue's
project on this host (empty session id = the queue owner), one of its roots (`SESSION_UPLOAD` as
`<upload_id>/<file_name>` or `SESSION_ARTIFACT`; anything else `INVALID_ARGUMENT`) and the path
under that root. One shared gate (`work_queue/session_file_source.rs`) runs before any byte is read,
for the RPC and the agent tool alike: the named session's `.session.yaml` must name the queue's
project under the sessions base the host-document resolver itself derives, else
`PERMISSION_DENIED`. The bytes ride the existing `resolve_host_document` gates; an upload is
copied, not consumed.

Full record: [`docs/dev/changesets/2026-11-30-work-item-attach-session-files.md`](../../../../docs/dev/changesets/2026-11-30-work-item-attach-session-files.md).
