# Attachment materialization (`tddy_session_files`)

Turning a start's attachments into files in a session's directory, and the host documents they may refer
to. About 5.1k production lines in the crate.

| Module | Holds |
|---|---|
| `svc_materialize_staged_attachment.rs` | `AttachmentState<'a>` and the staged-file and host-document materializers |
| `session_attachment_materialization.rs` | `impl AttachmentState`: `prepare_session_attachments` and `materialize_session_attachments` |
| `attachment_progress` | the progress reporter and the cleanup |
| `launch_session_files.rs` | `HostSessionFiles`, the owned form a launch or a split start is given as its `LaunchSessionFiles` port |
| `host_files.rs` | `HostFiles`, the host's `HostDocuments` (resolve a document, delete a staged upload) and `SessionFileStores` over its filesystem |
| `context_sync.rs` | `HostContextDirs`, the host's `ContextDirs`: it fills a context directory over the filesystem and context tree it holds |
| `api/` | what a caller needs without the handling: `AttachmentProgressSink`, `AttachmentMaterialization`, `AttachmentHome`, `TARGET_ATTACHMENTS_DIR`, the context-doc, host-document and session-file values, and the `SessionContextDocs`, `LaunchSessionFiles`, `ContextSource`, `ContextDirs`, `HostDocuments` and `SessionFileStores` ports |

`AttachmentState<'a>` is borrowed for one call and carries `config`, `tddy_data_dir`, `staging_base_dir`
and `peer_routing`. The launch topic (`tddy-agent-launch`), the split topic (`tddy-session-split`),
the agent topic (`tddy-session-agents`) and `tddy-daemon-rpc` name only `api/`:
`tddy-session-lifecycle` does not name this crate: the program that builds a host installs
`host_session_files::SessionFilesOnHost` (`DaemonSessionHost::with_session_files`), the
`HostSessionFilesSource` the host asks for each of them, and the host hands them on, `HostSessionFiles` to
`LaunchSessions` and `SplitSessions`, `HostContextDirs` to `SplitSessions`, and `HostFiles` to the
RPC handlers. The module names the peer routing
and local-instance helpers of `tddy-daemon-livekit` (`PeerRoute`, `local_instance_id_for_config`), so this
crate depends on it.

A host document attached by reference is read through `ReadHostDocument` with the scope `types.proto` defines
once (`HostDocumentScope`), which `connection.proto` and `session_files.proto` both import.

## Naming the attachments in the first prompt

`attachments_prompt_line(materialized, home)`, in `tddy-session-split`'s `attached_initial_prompt`, names every attachment that
**materialized** by the path its agent reads it at: `AttachmentHome::SessionDir` — the absolute path
under `<session dir>/artifacts/attachments/` — for an agent on this host, and
`AttachmentHome::TargetWorktree` — `.tddy/attachments/<basename>` (`TARGET_ATTACHMENTS_DIR`),
relative to the worktree — for one on a target, whose start copies the files there
(`tddy-agent-launch` `remote_attachments`). `tddy_session_split::attached_initial_prompt` takes the
materialized attachments and appends the line to a CLI start's first prompt, after the stack changeset line. Before it, nothing told an agent
its attachments existed.
