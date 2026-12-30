# Attachment materialization (`tddy_session_files`)

Turning a start's attachments into files in a session's directory, and the host documents they may refer
to. About 5.1k production lines in the crate.

| Module | Holds |
|---|---|
| `svc_materialize_staged_attachment.rs` | `AttachmentState<'a>` and the staged-file and host-document materializers |
| `session_attachment_materialization.rs` | `impl AttachmentState`: `prepare_session_attachments` and `materialize_session_attachments` |
| `attachment_progress` | the progress reporter and the cleanup |
| `launch_session_files.rs` | `HostSessionFiles`, the owned form a launch is given as its `LaunchSessionFiles` port |
| `api/` | what a caller needs without the handling: `AttachmentProgressSink`, `AttachmentMaterialization`, `TARGET_ATTACHMENTS_DIR`, the context-doc values and the `SessionContextDocs` and `LaunchSessionFiles` ports |

`AttachmentState<'a>` is borrowed for one call and carries `config`, `tddy_data_dir`, `staging_base_dir`
and `peer_routing`. The split start borrows it from its own handle (`tddy-session-split`
`attachment_state`). The launch topic (`tddy-agent-launch`) names only `api/`: `tddy-session-lifecycle`
builds a `HostSessionFiles` in `launch_sessions()` and hands it over as `LaunchSessions::session_files`. The module names the peer routing
and local-instance helpers of `tddy-daemon-livekit` (`PeerRoute`, `local_instance_id_for_config`), so this
crate depends on it.

A host document attached by reference is read through `ReadHostDocument` with the scope `types.proto` defines
once (`HostDocumentScope`), which `connection.proto` and `session_files.proto` both import.

## Naming the attachments in the first prompt

`attachment_prompt::attachments_prompt_line(materialized, home)` names every attachment that
**materialized** by the path its agent reads it at: `AttachmentHome::SessionDir` — the absolute path
under `<session dir>/artifacts/attachments/` — for an agent on this host, and
`AttachmentHome::TargetWorktree` — `.tddy/attachments/<basename>` (`TARGET_ATTACHMENTS_DIR`),
relative to the worktree — for one on a target, whose start copies the files there
(`tddy-agent-launch` `remote_attachments`). `tddy_session_split::attached_initial_prompt` takes the
materialized attachments and appends the line to a CLI start's first prompt, after the stack changeset line. Before it, nothing told an agent
its attachments existed.
