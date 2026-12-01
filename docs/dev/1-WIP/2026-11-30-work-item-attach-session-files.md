# 2026-11-30 — Attach a session's uploads (and other session files) to a work item

**Type:** Feature · **Status:** implemented (green in progress)

## Problem (State A)

`work_item_attach_file` (and `AttachWorkItemFile`) take three sources: a staged browser upload (the
web's arm), a path under the **queue owner's own** `artifacts/`, or a path in the project's main
repo. A file a user uploaded to the orchestrator's session lives in
`{session_dir}/uploads/<upload_id>/<file_name>` — outside `artifacts/` — so the only way an agent
can try to name it is `../uploads/…`, which `validate_path_shape` refuses ("relative_path must not
traverse"). No arm names any session other than the owner, so a child's findings or a sibling's
upload cannot be handed on either.

## Change (State B)

- **Proto** (`tddy-service/proto/work_queue.proto`): `WorkQueueFileSource.origin` gains
  `WorkQueueSessionFileRef session_file = 4` — `session_id` (empty = queue owner),
  `scope` (`SESSION_UPLOAD` | `SESSION_ARTIFACT`; any other scope `INVALID_ARGUMENT`) and
  `relative_path` (as the scope names one: `<upload_id>/<file_name>` for an upload).
- **Gate** (`tddy-daemon-rpc/src/work_queue/item_files.rs`): the named session must be a session of
  the queue's project on the queue-owning host (its `.session.yaml` `project_id`), else
  `PERMISSION_DENIED`. Bytes are read through `resolve_host_document` with the existing
  `SESSION_UPLOAD` / `SESSION_ARTIFACT` scopes, so path shape and canonical containment are the
  existing gates — no new path rules. An upload is **copied**, not consumed (unlike the staged arm).
- **Agent tool** (`tddy-tool-engine`): `work_item_attach_file` gains `upload_relative_path`
  (`<upload_id>/<file_name>`) and `source_session_id`. Parsing:
  - `upload_relative_path` → `FileSource::SessionFile { scope: Upload, session_id }`;
  - `artifact_relative_path` + `source_session_id` → `SessionFile { scope: Artifact, … }`;
  - `artifact_relative_path` alone keeps `FileSource::ArtifactRelativePath` (unchanged arm);
  - `source_session_id` with `repo_file_path` is refused; exactly one of the three paths.
- **Exec tool** (`tddy-daemon-rpc/src/exec_tool/work_queue_tools/item_file_ops.rs`): `read_source`
  maps `SessionFile` onto the same host-document resolve, with the same project gate as the RPC.
  Prefer one shared helper for the gate so the RPC and the exec tool cannot drift.
- **Docs**: `docs/ft/coder/work-item-files.md` (sources list), the orchestrator/home prompt line in
  `tddy-agent-launch/src/project_home_prompt.md` that describes the attach sources.

Out of scope: the web UI (it already uses the staged arm); worktree files (`SESSION_WORKTREE`) —
refused here; cross-host sessions (the named session must live on the queue-owning host).

## Red-phase surface (committed, behaviour pending)

- Proto message + oneof arm above.
- `FileSource::SessionFile { session_id, scope, relative_path }` and `SessionFileScope { Upload,
  Artifact }` in `tddy_tool_engine::work_queue_tools`.
- Both daemon arms returned a "not implemented yet" refusal (`UNIMPLEMENTED` on the RPC); replaced
  by the implementation in green.

## Failing tests (12 red + 1 guard)

| Package | Test | Pins |
|---|---|---|
| tddy-daemon-rpc | `tests/work_item_session_files_rpc_acceptance.rs` (6) | owner upload attached; upload copied not consumed; same-project session's upload + artifact; other project → `PERMISSION_DENIED`; traversal → `INVALID_ARGUMENT`; worktree scope → `INVALID_ARGUMENT` |
| tddy-tool-engine | `src/work_queue_tools/tests.rs` (4 red + 1 guard) | parse of `upload_relative_path` / `source_session_id`; refusals; owner-artifact arm unchanged (passes — regression guard) |
| tddy-tool-engine | `tests/work_item_file_tools_session_sources.rs` (2) | schema offers the two new properties; describes `<upload_id>/<file_name>` |

Run: `./dev cargo test -p tddy-daemon-rpc --test work_item_session_files_rpc_acceptance` and
`./dev cargo test -p tddy-tool-engine work_item_file_tools_session_sources work_queue_tools::tests`.

## Open questions

1. **Which sessions may lend files?** **Resolved as planned (2026-12-01):** any session of the
   queue's project on the owner host (same OS user by construction) — the same trust level the repo
   arm has. Implemented in `tddy-daemon-rpc` `work_queue/session_file_source.rs`, the one gate both
   the RPC and the agent tool run.
2. **Remote-target sessions** (Coder targets) keep uploads on another host — out of scope here;
   follow-up if wanted.
3. **Unbundle residual tripwire** — confirmed in green: no service method is added (a oneof arm on
   `WorkQueueFileSource` only), so the `unbundle_service_split` list is untouched.
