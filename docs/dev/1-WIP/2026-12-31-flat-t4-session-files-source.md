# flat-t4 n64b: the session host is given its session files (#flat-t4 64b)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-lifecycle` stops naming `tddy-session-files`, tests included. The program that builds a host installs the session
  files, as it installs the recipe manifests today.
- One port, `HostSessionFilesSource`, makes the five things the host builds itself today. It takes the place of
  `with_artifact_manifests`: the manifests are read only by the session files.
- No behaviour of the daemon changes.

## Rows cut

| Row | From | To |
|---|---|---|
| P305 | `tddy-session-lifecycle` | `tddy-session-files` |

## How large it is

By grep on `4f11eb921`:

- `DaemonSessionHost::new` is called in about 140 files. **Its signature does not change**, and most of them do not change.
- `with_artifact_manifests` is called in **38 files**. It goes, so each fails to compile until it says which session files it has.
  In a suite of a deep module that is one new line for one old one.
- About 20 production files change; no function of `tddy-daemon-rpc` does.
- 11 suites move whole (4,365 lines), with two tests of `stack_child_spawn_tests.rs` and one file of 170 lines.
- **A compile-only implementer can do most of it.** What the compiler does not show: a host of a wiring suite that had no manifests,
  and reads attachments, documents or a split session's context. It gets a refusal by name when the suite runs. Step 6 lists the
  candidates; CI decides.

**Where to split if it grows:** steps 1 and 5 compile and pass without the port. They can land first, as a PR that cuts no row; the
rest is then about 3/5.

## Boundaries

- Classes touched: `tddy-session-files/api` (interface); `tddy-session-files`, `tddy-session-lifecycle`, `tddy-session-split`,
  `tddy-agent-launch` (deep modules); `tddy-workflow` (contract); `tddy-daemon` (wiring); tests-only wiring parts.
- Edges gained, all to libraries, contracts or interfaces:
  - `tddy-session-files/api`: `tddy-daemon-kernel/config`, `tddy-host-service/api`. Neither reaches `tddy-session-files/api`.
  - `tddy-session-lifecycle`: `tddy-session-files/api`, in place of `tddy-session-files`.
  - `tddy-session-split`: `tddy-workflow`.
- No new package, no external crate new to the workspace, no new allowlist row.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-session-lifecycle` | 20,507 / 39,308 (over the limit) | 20,570 / 35,850 |
| `tddy-session-files` | 4,614 / 1,973 | 4,520 / 1,870 |
| `tddy-session-files:api` | 313 / 0 | 430 / 0 |
| `tddy-session-files/whole/wiring-tests` | 0 / 1,359 | 0 / 4,800 |
| `tddy-daemon-rpc` | 27,108 / 22,707 (over the limit) | 27,108 / 21,430 |
| `tddy-daemon-rpc/whole/worktree-tests` | 0 / 6,292 | 0 / 7,570 |

## Placement

**Streak:** `#flat-t4`, node 64b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/session-files-source`
**Why standalone:** its needs, n64 (#1607) and #1605, are on `master`.

## Dependencies

It needs no open PR to compile. It should start after #1651 and #1660 have landed, because it edits the same fixtures:

| PR | Files expected to overlap |
|---|---|
| #1651 (n43, in progress) | `handler_state.rs`, `svc_host_groups.rs`, `tddy-daemon/src/runtime/mount_host.rs`, `tddy-daemon-rpc/tests/support/mod.rs`, `tests/{agent_registry_support,harness_clis_support}/mod.rs`; `BUILD.bazel` and `Cargo.toml` of `tddy-session-lifecycle`, `tddy-session-split`, `tddy-agent-launch`, `tddy-daemon-rpc`; `Cargo.lock` |
| #1660 (n34b, in progress) | `stack_child_spawn_tests.rs`, `tests/{agent_registry_support,harness_clis_support}/mod.rs`; `BUILD.bazel` and `Cargo.toml` of `tddy-session-lifecycle`; `crates.json`; `Cargo.lock` |
| #1655 (n37b, planned) | `tests/agent_registry_support/mod.rs`, `BUILD.bazel` of `tddy-session-lifecycle` |
| #1661 (n34c, planned) | `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs` are possible: it changes the vaults a host is given |
| n47c (#1663, planned) | `Cargo.lock` |

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P305.json` is deleted. `guard_test` was run and fails on exactly that edge.
- No stubs are pushed.

## Green wave

After #1651 and #1660. One lane.

## Plan

### 1. Pure functions go to their users

The host calls four of them on the implementation. None needs a port, and a host with no session files must still answer them.

| Item, now in `tddy-session-files/src` | Goes to | Why there |
|---|---|---|
| `SHARED_CONTEXT_GLOBS`, `context_globs(spec_globs: Option<&[String]>) -> Vec<String>` (`context_files.rs`) | `tddy-workflow/src/session_type.rs` | users in `tddy-agent-launch` and `tddy-session-lifecycle`, which depend on it; it stands beside `is_no_agent_session_type` |
| `SessionContextAgent`, `context_agent_for_session(meta: &SessionMetadata) -> SessionContextAgent` (`context_files.rs`) | `svc_resolve_os_user.rs` of the host | its only production user |
| `default_staging_base_dir() -> PathBuf` (`session_attachment_staging.rs`) | `svc_host_builders.rs` of the host | its only production user |
| `attached_changeset_prompt_line`, `prompt_with_attached_changeset`, `is_node_changeset` (`stack_doc_attachments.rs`); `attachments_prompt_line`, `path_of` (`attachment_prompt.rs`) | `tddy-session-split/src/attached_initial_prompt.rs` | its function is their only production user |

`LaunchSessionFiles` then loses `context_globs`, `prompt_with_attached_changeset` and `attachments_prompt_line`, and
`attached_initial_prompt` loses its `files` argument. Callers:

- `context_globs`: `svc_start_sandboxed_cli_harness_session.rs`, `svc_resume_sandboxed_cli_harness_session.rs`,
  `svc_resolve_os_user.rs`.
- `attached_initial_prompt`: `cli_branch_starts.rs` of `tddy-agent-launch`, and the agent spawn of `tddy-session-split`.
- The double `NoAttachments` in `tddy-session-split/tests/split_room_hosting_port.rs` loses three methods.

Their unit tests go with them. Those of `stack_doc_attachments.rs` that take their attachments from an orchestrator's directory
name them as values instead. `tests/opencode_context_files.rs` is divided between the two new homes.

### 2. The port

`tddy-session-files/api/host_session_files.rs`:

```rust
/// Makes the session files of one host, over what the host lends it.
pub trait HostSessionFilesSource: Send + Sync {
    fn launch_files(&self, host: LaunchFilesHost) -> Arc<dyn LaunchSessionFiles>;
    fn context_dirs(&self, fs: Arc<dyn Fs>, tree: Arc<dyn ContextTree>) -> Arc<dyn ContextDirs>;
    fn host_documents(&self, fs: Arc<dyn Fs>) -> Arc<dyn HostDocuments>;
    fn session_file_stores(&self, fs: Arc<dyn Fs>) -> Arc<dyn SessionFileStores>;
    /// `FAILED_PRECONDITION` when no session files are installed.
    fn service(&self, ports: SessionFilesPorts) -> Result<Arc<LocalSessionFiles>, Status>;
}

/// What `HostSessionFiles` holds today, without the manifests.
pub struct LaunchFilesHost {
    pub config: DaemonConfig,
    pub tddy_data_dir: PathBuf,
    pub staging_base_dir: PathBuf,
    pub peer_routing: PeerRouting,
    pub fs: Arc<dyn Fs>,
    pub git: GitResolver,
    pub projects: Arc<dyn ProjectStore>,
    pub worktree_files: Option<Arc<dyn WorktreeFiles>>,
}
```

- `SessionFilesPorts`, `OsUserResolver`, `SessionContextScope` and `SessionContextScopes` move from `src/service.rs` to
  `api/service.rs`, unchanged. They are values and one trait.
- `LocalSessionFiles` is the `dyn SessionFilesService<…>` alias that `tddy-session-split/src/split_ports.rs` declares as
  `SplitSessionFiles`. It moves to `api/service.rs`, and `split_ports.rs` uses it. `split_ports.rs`,
  `svc_split_context_from_codebase_host.rs` and `svc_agent_host_ports.rs` name it.

`tddy-session-files/src/host_session_files.rs` implements it:

```rust
/// This host's session files. `manifests` finds each session's recipe manifest.
pub struct SessionFilesOnHost { pub manifests: Arc<dyn SessionArtifactManifests> }
```

Its five methods build what the host builds now: `HostSessionFiles`, `HostContextDirs`, `HostFiles` twice,
`SessionFilesServiceImpl::new`. `HostSessionFiles::manifests` stops being an `Option`; its refusal goes to step 3.

### 3. The host

New `connection_service/svc_session_files_wiring.rs`, in place of `svc_artifact_manifest_wiring.rs`:

```rust
pub fn with_session_files(self, source: Arc<dyn HostSessionFilesSource>) -> Self;
```

`HostPorts::artifact_manifests` becomes `session_files: Arc<dyn HostSessionFilesSource>`. `HostPorts::unwired()` sets
`NoSessionFiles`, private to that file, in the form of `NoAgentCapturer`:

| Asked | `NoSessionFiles` answers |
|---|---|
| attachments of a request that has none | none: there is nothing to do |
| attachments of a request that has some; a session's context documents; a context directory; a host document; the service | `FAILED_PRECONDITION`, "no session files are installed on this host" |
| a session file, written or listed | the same words, as `SessionFileError::Io` and `io::Error` |

| Place | Change |
|---|---|
| `handler_state.rs` | `host_documents()`, `session_file_stores()`, `host_session_files()` and the `context_dirs` of `split_sessions()` ask the source; their signatures stay |
| `svc_session_files_ports.rs` | `session_files_service()` asks the source; `session_files_ports()` stays |
| `svc_peer_routed_session_files.rs` | `local: Result<Arc<LocalSessionFiles>, Status>`; each of the 13 handlers takes it after its routing decision, so a request for another host is still forwarded, and a session room still opens |
| `lib.rs`, `connection_service.rs` | the two re-exports of `tddy_session_files` go. No other package names a module through them |
| `split_sessions()` | becomes `pub`; the `cfg(test)` `svc_split_delegators.rs` goes |

`tddy-daemon/src/runtime/mount_host.rs`:

```rust
.with_session_files(Arc::new(tddy_session_files::host_session_files::SessionFilesOnHost {
    manifests: Arc::new(tddy_workflow_recipes::recipe_resolve::RecipeManifests),
}))
```

`mount_entries.rs` does not change.

### 4. The double

`test_util/no_context_documents.rs`: `NoContextDocuments`, a source that answers a listing with no context document, and refuses
everything else as `NoSessionFiles` does. `test_host_with_config` and `signing.rs` install it. It is in `test_util` because
`NoKnownRecipes` is, and the hosts built there serve 88 files. `NoKnownRecipes` stays, for the wiring suites.

- **Suites of a deep module** put `.with_session_files(Arc::new(NoContextDocuments))` where they have
  `.with_artifact_manifests(Arc::new(NoKnownRecipes))`: 21 files of `tddy-session-lifecycle/tests`, `list_sessions_unit_tests.rs`,
  and `tddy-daemon-rpc/tests/{support/mod,project_update_delete_acceptance}.rs`. None asserts a context document.
- **Wiring suites** put `SessionFilesOnHost { manifests: Arc::new(NoKnownRecipes) }`: `session_sync_livekit_acceptance`,
  `refused_delete_keeps_the_session_acceptance`, `session_room_acceptance`; `cross_host_stack_parent_acceptance`,
  `project_home_session_tools_acceptance`, `project_home_remote_targets_acceptance`; `telegram_start_agent_from_spec`; and the
  four suites of `tddy-daemon`: `multi_host_acceptance`, `remote_managed_worktree_cross_host_acceptance`,
  `session_agent_remote_acceptance`, `session_room_cross_host_acceptance`.

### 5. Suites that move

They read or write real session files. Every assertion stays.

| Suite | To |
|---|---|
| `tddy-session-lifecycle/tests/`: `context_rpc_session_scope_acceptance`, `session_attach_staging_scope_acceptance`, `session_file_upload_rpc`, `session_files_service_acceptance`, `session_uploads_rpc`, `session_workflow_files_rpc`, `staging_rpc_acceptance` | `tddy-session-files/whole/wiring-tests` |
| `stack_child_spawn_tests.rs`: `a_child_started_from_the_dialog_is_told_to_read_its_changeset`, `a_child_started_before_its_documents_were_written_is_told_nothing`, with `with_shared_documents`, `with_documents_for`, `dialog_start_request`, `start_from_the_dialog`, `documents_held_by` | the same part, as `stack_child_dialog_start_acceptance.rs` |
| `split_context_from_codebase_host_tests.rs`, whole | the same part, through `split_sessions()` |
| `tddy-daemon-rpc/tests/`: `work_item_files_rpc_acceptance`, `work_item_session_files_rpc_acceptance`, `session_files_cross_host_acceptance`, `orchestrator_session_files_acceptance` | `tddy-daemon-rpc/whole/worktree-tests`; `tests/support/mod.rs` installs the real files under its `real-worktrees` feature |

A moved suite that starts from `test_service` builds its daemon as
`TestDaemon::from_arc(Arc::new(test_host(…).with_session_files(…)))`. The seven are named in `bazel/acceptance/` and in two
documents of `tddy-session-files`; those paths change.

### 6. Hosts that may need the real files, and do not say so today

They build a host without manifests and start a split session, or read a document. Give each the real source when it is refused:

- `tddy-session-lifecycle/whole/`: `remote_managed_worktree_acceptance`, `split_session_roster_routing_acceptance`,
  `sandboxed_codebase_lifecycle_acceptance`, `sandboxed_codebase_placement_acceptance`.
- `tddy-daemon-rpc/whole/`: `remote_managed_worktree_exec_tool_acceptance`, `remote_codebase_clone_placement_acceptance`,
  `sandboxed_codebase_lifecycle_exec_tool_acceptance`, `sandboxed_codebase_placement_exec_tool_acceptance`,
  `in_jail_conversation_acceptance`.
- `tddy-daemon/tests/`: `staging_forwarding_acceptance`, `session_attach_cross_host_acceptance`,
  `split_session_resume_acceptance`.

### 7. New tests

- A host with no session files refuses a start with an attachment, a listing and a `ReadHostDocument`, each by name; a start with no
  attachment passes that step. One file of units beside `svc_session_files_wiring.rs`.
- `SessionFilesOnHost` lists a session's attachments as context documents: covered by `session_list_context_docs_acceptance`, which
  builds through it instead of `HostSessionFiles`.

### 8. Manifests and docs

- `BUILD.bazel` and `Cargo.toml` of the packages above; `Cargo.lock`. `tddy-session-files/whole/wiring-tests` gains
  `tddy-session-lifecycle` and what the moved suites use.
- `packages/tddy-session-files/docs/{session-files-service,agent-context-sync}.md`, and the READMEs that name the edge.
- For `/green`: `//tools/flat-dependencies:all`; the units of `tddy-session-files`, `tddy-session-split`, `tddy-workflow` and
  `tddy-session-lifecycle`; both wiring parts that gain suites; every test target of the callers built.

## Decisions

- **One source, not five ports.** The host makes the five from one crate with the same fields. Five builders would let a program
  install half of them.
- **It takes the place of `with_artifact_manifests`.** Kept beside it, a host with manifests and no session files would compile and
  fail when it lists. Replaced, the compiler names all 38 places, and each is a host known to list sessions.
- **A builder and a refusal, not an argument of `DaemonSessionHost::new`.** The argument would change about 140 files. The refusal
  is by name, as for the other optional ports of the host. It costs what step 6 says.
- **A request with no attachment is not refused.** The implementation answers it without touching the disk today. It is the answer to
  the question, not a fallback.
- **The pure functions leave the port.** Kept in it, a host without session files would need a second copy of each rule.
  `context_globs` goes to a contract because two deep modules call it; it is a constant and a choice on an argument.
- **The suites go to the part of `tddy-session-files`.** They are about its service. `tddy-session-lifecycle/whole/wiring-tests`
  would come near the limit of 10,000 lines, and #1651 adds to it.
- **One PR, with a stated place to split.** The row needs all the steps. Steps 1 and 5 alone cut nothing, and a second PR takes a
  second CI run.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one file. `guard_test` then names the edge
  `tddy-session-lifecycle` to `tddy-session-files` alone, in 107 targets; the three other targets of `//tools/flat-dependencies` pass.
  Each use of `tddy_session_files` that a grep finds in `tddy-session-lifecycle`, tests included, has a line in steps 1 to 5, or
  names the interface already. Not proven until `/green` compiles and runs it: that the lists of steps 4 and 6 are complete, and that
  the moved suites need nothing private of the host but `split_sessions()`.

## TODO

- [ ] Rebase onto `master` after #1651 and #1660; repeat the greps of _How large it is_ and step 4.
- [ ] Step 1, a commit of its own.
- [ ] Steps 2 to 4.
- [ ] Step 5, then step 6 from what the suites report.
- [ ] New tests, manifests, docs; `lines.py`, and the numbers corrected here.
- [ ] Guard green with the row gone.
