# flat-t4 WC: session worktrees and session records behind their apis (#flat-t4 59)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-worktree/api` gains the base-sync values, `ChainParent`, and one port, `SessionWorktrees`, for setting up a session's worktree and resolving its bases. The git and disk work stays in `tddy-session-worktree`.
- `tddy-changeset/api` gains the `SessionNames` port (renaming a recorded session). The agent-run record and the elapsed-time formatter move to the library `tddy-changeset/format`.
- `tddy-session-activity`, `tddy-telegram-control` and `tddy-worktree-service` stop naming `tddy-core`: each name comes from the api or library that owns it.

## Rows cut

P247 `tddy-session-activity` -> `tddy-core`, P353 `tddy-telegram-control` -> `tddy-core`, P402 `tddy-worktree-service` -> `tddy-core`.

## Boundaries

- Classes: the three callers, `tddy-session-worktree` and `tddy-changeset` are deep modules; `tddy-changeset/format`, `tddy-session-worktree/head`, `tddy-session-activity/rules` and `tddy-ssh-key/login-run` are libraries. No class changes.
- New edges, none to an implementation from a deep module:
  - `tddy-session-worktree/api` -> `tddy-session-store/api` (`WorkflowError`)
  - `tddy-session-activity` -> `tddy-changeset/api`, `tddy-session-store/api`, `tddy-session-worktree/head`, `tddy-toolcall/api`
  - `tddy-telegram-control` -> `tddy-changeset/api`, `tddy-session-store/api`, `tddy-session-worktree/api`
  - `tddy-worktree-service` -> `tddy-changeset/api`, `tddy-session-store/api`, `tddy-session-worktree/api`, `tddy-ssh-key/login-run`
  - `tddy-tui` -> `tddy-changeset/format`
  - wiring: `tddy-daemon` and the wiring tests of `tddy-telegram-control` and `tddy-worktree-service` -> `tddy-session-worktree`; the wiring tests of `tddy-session-activity` -> `tddy-changeset`
- No new external crate, no allowlist row added, no re-export added to `tddy-core`.
- Size (`lines.py`, production / tests): `tddy-session-activity` 11,214 / 15,864, over the limit; it gains one builder and loses one suite to its wiring tests. Its split is separate planned work. `tddy-telegram-control` 6,619 / 4,569, `tddy-worktree-service` 6,263 / 4,502 (about 230 lines of an unconfigured git fake go), `tddy-session-worktree` 1,126 and its api 7, `tddy-changeset` 2,140, format 2,198, api 339. All stay far below the limit.
- Out of scope: other callers of these functions (`tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle`, `tddy-session-split`), and `tddy-core` in the wiring tests, which n87 removes.

## Placement

**Streak:** `#flat-t4` — node 59
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/worktree-changeset-ports`
**Why standalone:** both nodes it needs, #1582 and #1588, have landed.

## Dependencies

| Node | Overlap | Order |
|---|---|---|
| #1593 (n28, open) | `tddy-session-activity` and `tddy-telegram-control`: both `BUILD.bazel` and `Cargo.toml`, most of `src/`, the suites, `workflow_spawn.rs`, `telegram_wiring.rs`, `svc_activity_ports.rs`. It adds `user_dirs` to `TelegramWorkflowSpawn` where this node adds `session_worktrees`, and **creates `tddy-session-activity/whole/wiring-tests`**, where it moves `own_session_rename_acceptance` | **#1593 lands first.** This node needs that part for the same suite |
| #1600 (n35, open) | `tddy-session-activity` (P253): `BUILD.bazel` and imports | whoever lands second merges |
| #1598 (n26, open) | `tddy-session-activity` (P592): `BUILD.bazel` and the usage readers | the same |
| #1592 (n27, open) | `tddy-telegram-control/whole/wiring-tests`: manifests and `telegram_start_agent_from_spec.rs` | the same |

Needed by: n68, n72, n74, n76, n80, n84.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the three row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** after #1593 lands
**Blocks:** n68, n72, n74, n76, n80, n84

## Plan

### 1. `tddy-session-worktree/api`

- New `api/base_sync.rs`: `BaseSyncRefs { base_ref, base_sha, head_ref, head_sha: String }` and `BranchBaseSync { base_branch, base_ref, head_ref: String, behind_count, ahead_count: u32, has_conflicts: bool, conflicted_paths: Vec<String> }`, moved whole. `src/base_sync.rs` keeps the three functions and re-exports the values.
- New `api/session_worktrees.rs`:

```rust
#[derive(Debug, Clone, Copy)]
pub struct ChainParent<'a> { pub sessions_root: &'a Path, pub parent_session_id: &'a str }

pub trait SessionWorktrees: Send + Sync {
    /// resolve_persisted_worktree_integration_base_for_session
    fn persisted_integration_base(&self, session_dir: &Path, repo_root: &Path) -> Result<String, String>;
    /// setup_worktree_for_session_with_integration_base
    fn set_up_with_integration_base(&self, repo_root: &Path, session_dir: &Path, integration_base_ref: &str) -> Result<PathBuf, String>;
    /// resolve_chain_integration_base_ref_from_parent_session_on
    fn chain_base_of_parent(&self, parent: ChainParent<'_>, child_project_repo: &Path) -> Result<String, WorkflowError>;
    /// integrate_chain_base_into_session_worktree_bootstrap
    fn integrate_chain_base(&self, parent: ChainParent<'_>, child_session_dir: &Path, child_project_repo: &Path, resolved_origin_ref: &str) -> Result<(), WorkflowError>;
}
```

- `tddy-session-worktree` gains the adapter `GitSessionWorktrees { git: GitProgram, plumbing: Arc<dyn GitPlumbing>, fs: Arc<dyn Fs> }`, each method calling the free function named above it. The free functions keep their signatures for their other callers.

### 2. `tddy-changeset`

- `format/src/agent_run_record.rs` (library): `AGENT_RUN_RECORD`, `AgentRun`, `agent_run_on(fs: &dyn Fs, session_dir: &Path) -> Option<AgentRun>`, `record_agent_running_on(fs: &dyn Fs, session_dir: &Path) -> io::Result<()>`, and the text of a record as `AgentRun::to_record(&self) -> String`. `record_agent_ended_on` and `stamp_agent_stop_time_on` also rewrite `.session.yaml`; they stay in `src/agent_run_record.rs`, which re-exports the rest as its sibling modules do.
- `format/src/elapsed_format.rs` (library): `format_elapsed_compact(duration: Duration) -> String` with its tests. It leaves `tddy-changeset`; `tddy-tui/src/ui.rs`, its one other caller, names the library.
- `api/session_names.rs`:

```rust
pub enum RenameSessionError { Invalid(DisplayNameError), Unreadable(WorkflowError), Unwritable(WorkflowError) }
pub trait SessionNames: Send + Sync {
    fn rename(&self, session_dir: &Path, raw: &str) -> Result<Option<String>, RenameSessionError>;
}
```

  `src/session_display_name.rs` keeps `rename_session`, re-exports the error, and gains the adapter `RecordedSessionNames { fs: Arc<dyn Fs> }`.

### 3. Callers

- **P402 `tddy-worktree-service`**
  - `service.rs`, `service/host.rs`: the field and constructor parameter `plumbing: Arc<dyn GitPlumbing>` become `session_worktrees: Arc<dyn SessionWorktrees>`; `restore_session_worktree` was the only reader. The parameter count stays seven.
  - `test_util.rs`: `test_plumbing()` becomes `test_session_worktrees()`, which panics when used, as today.
  - `base_sync_cache.rs`: the values from `tddy-session-worktree/api`. `branch_owner.rs`, `service/inspector.rs`, `target_worktrees.rs`, `target_worktree_stats.rs`: records from `tddy-changeset/api`, `SESSIONS_SUBDIR` from `tddy-session-store/api`.
  - `shell_single_quote` in `bazel_cache.rs`, `target_worktree_stats.rs`, `target_worktrees.rs`, `worktree_loss.rs`, `remote_git_service/request.rs`: from `tddy-ssh-key/login-run`, where it is defined.
  - Construction sites: `tddy-daemon/src/runtime/mount_host.rs`, `test_util.rs`, suites `stream_worktree_stats_rpc`, `worktree_key_gate_acceptance`, `worktree_files_rpc`, `stream_read_worktree_file_rpc_acceptance`, and in the wiring tests `target_session_support/mod.rs` and `worktrees_rpc.rs`, which pass `GitSessionWorktrees` over `GitCli`.
- **P353 `tddy-telegram-control`**
  - `TelegramWorkflowSpawn` gains `session_worktrees: Arc<dyn SessionWorktrees>`; `git` and `plumbing` stay for the branch pickers.
  - `merge_chain_integration_base_with_explicit_operator_overrides` takes `worktrees: &dyn SessionWorktrees` in place of `git`, `plumbing` and `fs`. Callers: `workflow_launch.rs`, `tests/session_chaining_phase2_acceptance.rs`, the wiring suite `telegram_chain_base_merge.rs`. The first suite also asserts two function names in the source text; it asserts the port's method names instead.
  - Paths only: `telegram_bot.rs`, `telegram_session_control/{callbacks,chaining_and_listing,mod,session_start,types}.rs`, `tests/support/session_ports.rs`, `tests/telegram_tracked_session_acceptance.rs`.
  - Construction sites: `tddy-daemon/src/runtime/telegram_wiring.rs` and the wiring suites `telegram_deleted_project_picker`, `telegram_start_agent_from_spec`, `telegram_branch_conflict_acceptance`, `telegram_start_cursor_acceptance`, `telegram_session_control_integration` (two), `telegram_start_claude_acceptance`, `telegram_workflow_launch_acceptance`.
- **P247 `tddy-session-activity`**
  - `ActivityServiceImpl` gains `with_session_names(Arc<dyn SessionNames>)`. Without it `RenameOwnSession` answers `FAILED_PRECONDITION` naming the missing port, the shape `with_own_session_ssh_keys` has. `service/own_session_name.rs` calls the port. Injector: `svc_activity_ports.rs` in `tddy-session-lifecycle`.
  - `session_reader.rs`: `agent_run_on` and `reads_host_paths` from the format library. `session_list_enrichment.rs`: `format_elapsed_compact` from it.
  - `service/hook_reports.rs`: `read_head_commit_on` from `tddy-session-worktree/head`.
  - `service/own_session_ssh_key.rs`: `SshKeyRequest`, `SshKeyResponse` from `tddy-toolcall/api`.
  - `SessionActivityStatus`, `ASK_USER_QUESTION_TOOL`, `REQUEST_USER_INPUT_TOOL` (`session_notifications.rs`, `pending_question_record.rs`, `service/hook_reports.rs`): from `tddy-session-activity/rules`.
  - Everything else (session metadata, changeset and work-queue reads and writes, activity records, pending questions, conversations, labels, session paths, `WorkflowError`, `SESSIONS_SUBDIR`) is in `tddy-changeset/api`, its format library or `tddy-session-store/api` already: paths only, in the rest of the files that name `tddy_core`.
  - `tddy_core::testing::a_session_metadata` in `session_reader.rs`'s tests and the suites `bazel_cache_release_acceptance`, `branch_owner_unit`, `session_liveness_states`: `SessionMetadata::initial_tool`, the constructor every session start uses. `write_session_yaml` becomes `write_session_metadata_on`. `session_liveness_states` writes its ended record with `AgentRun::to_record`.

### 4. Suites that move

`own_session_rename_acceptance` asserts what a real rename records, so it runs in `tddy-session-activity/whole/wiring-tests` over `RecordedSessionNames`. #1593 already moves it there. The unit tests of `agent_run_record` split with their functions. No other suite moves.

### 5. Gates

Guard; `-Dwarnings` builds and test-target builds of `tddy-session-worktree`, `tddy-changeset`, their apis and format, the three callers and their wiring tests, and `tddy-tui`; builds of `tddy-session-lifecycle` and `tddy-daemon`, about 10 targets a batch.

## Decisions

- **One port for the worktree operations, not one per caller.** Both callers need the same git, plumbing and filesystem, which the adapter now holds. It has only the four operations they call; n74 and n76 add the ssh-environment ones.
- **The agent-run record goes to the format library, not to the api the node map names.** An api holds no behaviour. The library's recorded purpose is the on-disk stores that go through the `Fs` port, like the activity records and pending questions beside it. The two functions that rewrite `.session.yaml` use the api's store functions, which a library cannot, so they stay.
- **Renaming is a port, not a function in the api.** `tddy-agent-launch` and `tddy-daemon-rpc` call it too, so n76 and n84 reuse it. Rejected: repeating the read, normalise and write steps in the caller.
- **`tddy-session-lifecycle` builds `RecordedSessionNames` itself**, through its existing `tddy-core` edge (P286). It is a deep module, so n80 has to move this to the wiring. Threading the port through the session host now would touch that host's many test constructors.
- **`tddy-changeset` re-exports the moved agent-run items at their module path**, as it does for every other module of its library; no caller outside this node changes. `elapsed_format` has one other caller, so that caller is repointed and nothing is re-exported.
- **No shared test builder.** Moving `a_session_metadata` out of `tddy-changeset` would repoint about 60 files of other crates, and `tddy-changeset` may not depend on its `testonly` fixtures.
- **The wiring tests keep `tddy-core`.** They are wiring packages, no row holds them, and n87 repoints them all.
- **Contract self-review:** the three deleted files are the three rows of `Rows cut`. Every item the three crates name from `tddy_core`, tests included (74, 27 and 17 distinct paths with the wiring tests), was traced to its owner; each is in an api or library today, moves there in Plan §1-2, or is called through a port. No row is left out and no follow-up node is needed.

## Risks

- `tddy-changeset/format` is low in the graph: adding two modules rebuilds most of the workspace once.
- #1593 rewrites the same imports and structs. Starting `/green` before it lands means resolving most of this diff twice.
- `tddy-session-lifecycle/tests/no_agent_name_gates.rs` and `tddy-daemon-kernel`'s `telegram_extraction_shape.rs` read other crates' sources by text and must stay green.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
