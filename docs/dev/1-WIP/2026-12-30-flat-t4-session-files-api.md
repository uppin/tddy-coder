# flat-t4 AZ: three callers off tddy-session-files (#flat-t4 64)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-files/api` gains what its callers still take from the implementation: the source a context directory is synced from and a port that fills one, a port that resolves host documents and deletes staged uploads, and a port for a session's own files. `LaunchSessionFiles` gains the two prompt lines that name attachments.
- `tddy-daemon-rpc`, `tddy-session-agents` and `tddy-session-split` use only that api. The implementations stay in `tddy-session-files`; `tddy-session-lifecycle` passes them in, as it does for the launch today.

## Rows cut

P145 `tddy-daemon-rpc` -> `tddy-session-files`, P268 `tddy-session-agents` -> `tddy-session-files`, P333 `tddy-session-split` -> `tddy-session-files`.

Left out: **P305** `tddy-session-lifecycle` -> `tddy-session-files` (see Decisions).

## Boundaries

- Classes: `tddy-session-files` and its callers are deep modules; `tddy-session-split/whole/wiring-tests` is wiring (tests only). No class changes, no new package.
- New edges, none to an implementation from a deep module:
  - `tddy-session-files/api` -> `tddy-projects/api` (`ProjectStore`), `tddy-sandbox/api` (`ContextManifest`)
  - `tddy-daemon-rpc`, `tddy-session-agents`, `tddy-session-split` -> `tddy-session-files/api`
- No new external crate, no allowlist row added, no re-export added to `tddy-core`.
- Size (`lines.py`, production / tests): `tddy-session-files` 4,560 / 1,893 and its api 184, which gains about 150; `tddy-session-split` 4,179 / 2,168, which gains about 60; `tddy-session-agents` 7,392 / 3,627. Treatment: none. `tddy-daemon-rpc` (25,566 / 46,771) and `tddy-session-lifecycle` (19,743 / 48,765) are over the limit already and change by a few lines; their splits are separate planned work.
- Out of scope: P277 (n37), P278 `tddy-session-files` -> `tddy-worktree-service`, and `tddy-daemon`, which is wiring and keeps the crate's paths.

## Placement

**Streak:** `#flat-t4` — node 64
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-files-api`
**Why standalone:** the one node it needs, #1587, has landed.

## Dependencies

No behaviour need on an open node. Every PR below except #1593 holds only its plan and its row deletions so far, so the overlap is read from the plans. Whoever lands second merges.

| Node | Overlap |
|---|---|
| #1605 (n37, draft) | **The real overlap.** `api/launch_session_files.rs`: it makes `context_docs` return a `Result`, this node adds two methods, and the fake in `split_room_hosting_port.rs` (§ 5) follows its signature. `HostSessionFiles` gains `manifests`; § 6 builds that struct in one place, so the field is set once. `handler_state.rs`; the manifests of `tddy-session-files`, `tddy-daemon-rpc`, `tddy-session-lifecycle`. It edits `stack_doc_attachments.rs` (an import), which this node leaves alone |
| #1604 (n60, draft) | `tddy-session-agents`: `BUILD.bazel`, and import lines of `svc_ensure_session_room_for_agents.rs` and `svc_provision_agent_clone.rs`. `handler_state.rs`: `agent_roster` there, `split_sessions` and `launch_sessions` here |
| #1600 (n35, draft) | `tddy-session-agents`: `BUILD.bazel` and import lines |
| #1598 (n26, draft) | `tddy-session-agents/BUILD.bazel`, `handler_state.rs`, `tddy-session-split/tests/split_room_hosting_port.rs` (another field) |
| #1593 (n28, ready) | `handler_state.rs`, one line |

Needed by: n64b below.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the three row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n64b

## Plan

### 1. `tddy-session-files/api`

- `context_sync.rs` (new)

```rust
/// Moved whole from src/context_sync.rs.
pub trait ContextSource: Send + Sync {
    fn manifest(&self) -> Result<ContextManifest, Status>;
    fn read(&self, rel_path: &str) -> Result<Vec<u8>, Status>;
}

pub trait ContextDirs: Send + Sync {
    /// ContextSyncer::populate, over the filesystem and context tree the adapter holds.
    fn populate(
        &self,
        context_dir: &Path,
        preamble: &str,
        globs: &[String],
        guidance_files: &[PathBuf],
        source: &dyn ContextSource,
    ) -> Result<(), Status>;
}
```

- `host_documents.rs` (new): `HostDocumentRoots<'a> { os_user: &'a str, tddy_data_dir: &'a Path, staging_base_dir: &'a Path, projects: &'a dyn ProjectStore }` and `ResolvedHostDocument { path: PathBuf, byte_size: u64 }`, moved whole, and

```rust
/// Which document: the last four parameters of resolve_host_document_on.
#[derive(Clone, Copy)]
pub struct HostDocumentAddress<'a> {
    pub scope: HostDocumentScope,
    pub session_id: &'a str,
    pub project_id: &'a str,
    pub relative_path: &'a str,
}

pub trait HostDocuments: Send + Sync {
    /// host_documents::resolve_host_document_on
    fn resolve(&self, git: &GitProgram, roots: HostDocumentRoots<'_>, address: HostDocumentAddress<'_>) -> Result<ResolvedHostDocument, Status>;
    /// staging_root_for, then delete_staged_attachment_on
    fn delete_staged(&self, os_user: &str, staging_base_dir: &Path, staging_id: &str, file_name: &str) -> Result<(), Status>;
}
```

- `session_files.rs` (new): `SESSION_FILES_DIR`, `MAX_SESSION_FILE_NAME`, `SessionFile { name: String, size_bytes: u64, modified_unix_ms: u64 }` and `SessionFileError` with its `Display`, moved whole, and

```rust
pub trait SessionFileStores: Send + Sync {
    /// SessionFileStore::open(session_dir).write_on
    fn write(&self, session_dir: &Path, name: &str, content: &str) -> Result<SessionFile, SessionFileError>;
    /// SessionFileStore::open(session_dir).list_on
    fn list(&self, session_dir: &Path) -> std::io::Result<Vec<SessionFile>>;
}
```

- `attachment_prompt.rs`: `AttachmentHome<'a> { SessionDir(&'a Path), TargetWorktree }` moves here. Its method `path_of` reads the artifact layout and has one caller, so it stays in the implementation as a function.
- `launch_session_files.rs`: `LaunchSessionFiles` gains

```rust
    /// stack_doc_attachments::prompt_with_attached_changeset
    fn prompt_with_attached_changeset(&self, initial_prompt: &str, materialized: &[SessionAttachment]) -> String;
    /// attachment_prompt::attachments_prompt_line
    fn attachments_prompt_line(&self, materialized: &[SessionAttachment], home: AttachmentHome<'_>) -> Option<String>;
```

### 2. `tddy-session-files`

- The modules the types leave (`context_sync`, `host_documents`, `session_files`, `attachment_prompt`) re-export them at their present paths, for the crate's own code and its wiring callers.
- Two adapters, each calling only the functions named in § 1:
  - `HostContextDirs { fs: Arc<dyn Fs>, tree: Arc<dyn ContextTree> }`: `ContextDirs`.
  - `HostFiles { fs: Arc<dyn Fs> }`: `HostDocuments` and `SessionFileStores`.
- `HostSessionFiles` implements the two new methods.
- `PrefetchedContext` and `context_entry_from_wire` leave for § 5.
- `service.rs` is over its budget (`docs/code-issues/oversized-file-service.md`) and does not change.

### 3. P268 `tddy-session-agents`

One item, `api::attachment_progress::AttachmentProgressSink`, in `svc_ensure_session_room_for_agents.rs` and `svc_provision_agent_clone.rs`: the path becomes `tddy_session_files_api::api::…`. The other mentions are comments.

### 4. P145 `tddy-daemon-rpc`

| Use | File | Becomes |
|---|---|---|
| `resolve_host_document_on`, `HostDocumentRoots` | `exec_tool/work_queue_tools/item_file_ops.rs` `read_source` | `HostDocuments::resolve`, from a new field of `FileEnv` |
| the same | `work_queue/item_files.rs` `read_host_document_bytes` | the same, from the handler |
| `staging_root_for`, `delete_staged_attachment_on` | `work_queue/item_files.rs` `attach_work_item_file_rpc` | `HostDocuments::delete_staged`; its result is still ignored |
| `SessionFileStore`, `SessionFile` | `exec_tool/session_files.rs` | `SessionFileStores`; `DaemonSessionFiles` holds it in place of `fs` |
| `SESSION_FILES_DIR` | `tests/session_files_cross_host_acceptance.rs` | the api's constant |
| `write_staged_chunk_on`, `staging_root_for`, `default_staging_base_dir` | `tests/work_item_files_rpc_acceptance.rs` | see below |

- `WorkQueueRpcHandler` gets `host_documents: Arc<dyn HostDocuments>`; `ExecToolRpcHandler` gets that and `session_file_stores: Arc<dyn SessionFileStores>`; `DaemonStackTools` and `FileEnv` carry the first. `from_host` fills them from the host (§ 6), over the `fs` the handlers share with it.
- The git is resolved where it is now, before the call, with the same error text.
- `work_item_files_rpc_acceptance` stays and keeps every assertion. It stages its files through the host's `UploadStagedAttachmentChunk` (`session_files_service()`), which calls `write_staged_chunk_on` for the user `TEST_TOKEN` names, and reads the staged copy under `staging_base_dir()` joined with that user.

### 5. P333 `tddy-session-split`

| Use | File | Becomes |
|---|---|---|
| `AttachmentProgressSink`, `AttachmentMaterialization` | `split_ports`, `split_claude_cli_start`, `split_forward_stream`, `svc_start_sandboxed_codebase_session`, `svc_spawn_split_agent`, `tests/split_room_hosting_port` | the api's path |
| `AttachmentState` | `split_ports.rs` `attachment_state`, used in `svc_spawn_split_agent.rs` | `SplitSessions::session_files: Arc<dyn LaunchSessionFiles>`; `attachment_state` goes |
| `attachments_prompt_line`, `AttachmentHome`, `prompt_with_attached_changeset` | `attached_initial_prompt.rs` | `attached_initial_prompt(files: &dyn LaunchSessionFiles, req, materialized, sessions_base, session_id)` |
| `ContextSource` | `split_session.rs` | the api's trait |
| `ContextSyncer::populate` | `split_session.rs` `build_split_context_dir_on` | `ContextDirs::populate` |
| `PrefetchedContext`, `context_entry_from_wire` | `svc_split_context_from_codebase_host.rs` | move here: this crate is the only production user of both |

- `build_split_context_dir_on` and `prepare_split_agent_wiring` take `context_dirs: &dyn ContextDirs` in place of `tree: &dyn ContextTree`, which they use for nothing else.
- `SplitSessions` gets `session_files` and `context_dirs`, both required, and loses `staging_base_dir` and `sandbox_ports`, which nothing else reads.
- Callers outside the crate:
  - `tddy-agent-launch/src/cli_branch_starts.rs` passes its `session_files`.
  - `tddy-session-lifecycle/tests/session_room_acceptance.rs` (2 calls) and the wiring tests `context_sync_acceptance`, `split_context_dir_preamble`, `split_agent_wiring_acceptance` pass a `HostContextDirs` over the filesystem and tree they pass today.
  - `svc_split_delegators.rs` in `tddy-session-lifecycle` (tests only) names `PrefetchedContext` at its new path.
- `tests/split_room_hosting_port.rs` builds a `SplitSessions`. Its start attaches nothing and stops before a context directory, so its fake session files answer an empty request with no attachments and the prompt unchanged, and refuse the rest; its fake context directories refuse every call.

### 6. `tddy-session-lifecycle`

`handler_state.rs` only; the edge stays.

- `split_sessions` and `launch_sessions` share one function that builds `HostSessionFiles` from the host's fields. `AttachmentState` is given the same values today in both.
- `split_sessions` passes `HostContextDirs` over the host's `fs` and `sandbox_ports.context_tree`.
- New `host_documents()` and `session_file_stores()`, each a `HostFiles` over the host's `fs`, for the handlers of § 4.

### 7. Manifests

The three callers' `BUILD.bazel` name `//packages/tddy-session-files/api`; the api's gains the two labels of Boundaries. `Cargo.toml` does not change: an api has no Cargo package.

### 8. Suites

None moves. The unit tests of `attachment_prompt.rs`, `stack_doc_attachments.rs` and `session_files.rs` stay beside their functions. New tests, in `tddy-session-files`: `HostFiles::delete_staged` removes the file and its marker under the user's root; `PrefetchedContext::new` refuses an entry without bytes (in `tddy-session-split`, untested today).

### 9. Gates

Guard; `-Dwarnings` builds and test-target builds of `tddy-session-files` with its api, `tddy-session-agents`, `tddy-session-split` and its wiring tests; builds of `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle` and `tddy-daemon` with the suites named above, about 10 targets a batch.

## Decisions

- **P305 is left out; follow-up node n64b (needs this node and #1605).** The uses could all go behind a port, but the row is its own cascade. The session host builds the crate's service (`SessionFilesServiceImpl` over `SessionFilesPorts`) and its `HostSessionFiles`, so the wiring would have to pass both in, and every host that lists sessions would need them:
  - 111 files in `tddy-session-lifecycle` and `tddy-daemon-rpc` call `DaemonSessionHost::new`, and #1605 already lists which of them need a stand-in to list sessions. Doing it here would edit those files twice.
  - Seven suites, 3,090 lines, test the real service through the host and would move to a new wiring-tests package, with parts of `session_room_acceptance` and two in-crate test modules that use private methods.
  - n64b also deletes the re-exports of this crate in `tddy-session-lifecycle` (`lib.rs`, `connection_service.rs`). Nothing outside that crate uses them.
- **`tddy-session-lifecycle` builds the adapters**, as it builds `HostSessionFiles` today and as #1604 does for its drivers. It is a deep module, so n64b moves that to the wiring.
- **The prompt lines go through the port and do not move.** `prompt_with_attached_changeset` recognises a document by the path `stack_doc_attachments` writes, and the tests join the two. Rejected: moving them to `tddy-session-split`, which separates that pair, and a new library part, because recognising the changeset is a domain decision. `LaunchSessionFiles::context_globs` is a pure function behind the same port already.
- **`tddy-session-split` takes `LaunchSessionFiles` whole**, not a smaller trait. `attached_initial_prompt` is called from the launch too, which holds that port.
- **`HostDocumentAddress` is a struct** because `resolve` with `self` would have eight parameters. Its fields are those of the function, in order.
- **`context_entry_from_wire` leaves its inverse behind.** The two are the only places that read and write "no link" as an empty string; each doc comment names the other. An api holds no conversion, and a port for one is out of proportion.
- **No behaviour changes, and no fallback is added.** All new fields are required, so there is no new "missing port" state.
- **Contract self-review:** the three deleted files are the three rows of `Rows cut`. Every `tddy_session_files::` use in the three crates, tests included, is in § 3, § 4 or § 5 with where it goes. None of the three reaches the crate through the re-exports of `tddy-session-lifecycle`.

## Risks

- `HostContextDirs` holds a filesystem, and `build_split_context_dir_on` still takes one. A caller that passes two different ones would write half a directory to each; `/green` checks that every call passes the same.
- `tddy-session-files/api` is under `tddy-agent-launch` and `tddy-session-activity`: the new modules rebuild both once.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
