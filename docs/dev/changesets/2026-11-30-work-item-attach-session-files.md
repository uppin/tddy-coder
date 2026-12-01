# 2026-11-30 — Attach a session's uploads (and other session files) to a work item

**Type:** Feature · **Packages:** `tddy-service` (proto), `tddy-client-web` (generated),
`tddy-daemon-rpc`, `tddy-tool-engine`, `tddy-agent-launch` ·
Feature: [work-item-files.md](../../ft/coder/work-item-files.md)

## Problem

`work_item_attach_file` (and `AttachWorkItemFile`) took three sources: a staged browser upload (the
web's arm), a path under the **queue owner's own** `artifacts/`, or a path in the project's main
repo. A file a user uploaded to the orchestrator's session lives in
`{session_dir}/uploads/<upload_id>/<file_name>` — outside `artifacts/` — so the only way an agent
could name it was `../uploads/…`, which the path gate refuses. And no arm named any session other
than the owner, so a child's findings or a sibling's upload could not be handed on either.

## What changed

- **`work_queue.proto`**: `WorkQueueFileSource.origin` gains `WorkQueueSessionFileRef session_file`
  — `session_id` (empty = the queue owner), `scope` (`SESSION_UPLOAD` |
  `SESSION_ARTIFACT`; anything else `INVALID_ARGUMENT`) and `relative_path` (as the scope names
  one: `<upload_id>/<file_name>` for an upload). Generated TS regenerated in both copies.
- **One shared gate** (`tddy-daemon-rpc/src/work_queue/session_file_source.rs`) runs for both
  daemon attach paths — the RPC and the agent tool — so they cannot drift: the named session must
  be a session of the queue's project on this host (its `.session.yaml` names the same project,
  read under the sessions base the host-document resolver itself derives), else a permission
  refusal. Bytes ride the existing `resolve_host_document` with the `SESSION_UPLOAD` /
  `SESSION_ARTIFACT` scopes, so path shape and canonical containment stay the existing gates; no
  new path rules. An upload is **copied**, not consumed (unlike the staged arm).
- **Agent tool** (`tddy-tool-engine`): `work_item_attach_file` gains `upload_relative_path`
  (`<upload_id>/<file_name>`) and `source_session_id` — `upload_relative_path` names a session's
  upload, `artifact_relative_path` + `source_session_id` that session's artifacts,
  `artifact_relative_path` alone keeps the owner-artifact arm, and `source_session_id` beside
  `repo_file_path` (a repo file belongs to no session) and any two-sources call are refused.
- **Prompt** (`tddy-agent-launch/src/project_home_prompt.md`): the attach-sources line names the
  session sources.

Out of scope: the web UI (it already uses the staged arm); worktree files (`SESSION_WORKTREE`) —
refused; cross-host sessions (the named session must live on the queue-owning host) — a follow-up
if wanted.

## Tests

`packages/tddy-daemon-rpc/tests/work_item_session_files_rpc_acceptance.rs` (6 — owner upload
attached and copied, a same-project session's upload and artifact, another project's session
refused, a traversal refused, a worktree scope refused),
`tddy-tool-engine` `work_queue_tools::tests` (4 parse tests + the owner-artifact regression guard)
and `tests/work_item_file_tools_session_sources.rs` (2 — the schema offers and describes the new
properties).
