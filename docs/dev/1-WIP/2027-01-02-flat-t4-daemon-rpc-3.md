# flat-t4 n84b: the daemon's RPC handlers off `tddy-core` (#flat-t4 84b)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-rpc`, its unit tests and its own suites name each type and function of `tddy-core` in the library, contract or interface that owns it.
- Only paths, `use` lines and two manifests change. No function body, signature, record or answer does.

## Rows cut

| Row | From | To |
|---|---|---|
| P128 | `tddy-daemon-rpc` | `tddy-core` |

## What was verified on `394d15b23` (n84a's plan, on #1713)

81 files in `src/` and 27 in `tests/` name `tddy_core`, the suite n84a moves out not counted. `tddy-core` is a facade of re-exports, and after n84a every name used here has an owner that
`tddy-daemon-rpc` may depend on. `whole/{wiring,worktree,coding-agent}-tests` go on naming `tddy-core`: they are wiring parts.

### Why this is no move of over 15 files

No item changes place, so the engine session has no repro case in it: it is one crate's `use` paths, 108 files, rewritten by the mapping below.

## Boundaries

- Edges gained by `tddy-daemon-rpc`: `tddy-session-store/api` (an interface). `tddy-changeset/{api,format}`, `tddy-session-worktree/api` and `tddy-toolcall/api` are there after n84a.
- No new crate, external crate, allowlist row or re-export. No edit outside `packages/tddy-daemon-rpc`, except the row file, `Cargo.lock` and the docs at wrap.

## Placement

**Streak:** `#flat-t4`, node 84, second of two
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/daemon-rpc-3`

## Dependencies

- n84a (#1717) lands first: it owns the ports and moves without which the edge cannot go. Do not build them here.
- Build it after the open `#queue-truth` PRs that edit this crate have landed: #1699, #1702, #1703, #1705. They edit files of the list below. If one lands later, take its side of every conflict and apply the mapping again.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `tools/flat-dependencies/allowlist/P128.json` is deleted.
- [x] `//tools/flat-dependencies:all` with the row gone: see `## Decisions`, contract self-review.
- No stubs are pushed.

## Green wave

One run, one commit. Take the list of files again from the current master first (`grep -rl tddy_core packages/tddy-daemon-rpc/{src,tests}`): the list below is today's.

## Plan

### The mapping

| Name under `tddy_core::` | Path after |
|---|---|
| `WorkflowError` | `tddy_session_store_api::api::error::WorkflowError` |
| `output::SESSIONS_SUBDIR` | `tddy_session_store_api::api::output::SESSIONS_SUBDIR` |
| `read_session_metadata_on`, `write_session_metadata_on`, `session_metadata::write_session_metadata_on` | `tddy_changeset_api::api::session_metadata::…` |
| `SessionMetadata`, `session_metadata::{SessionMetadata, PROJECT_HOME_ROLE, is_orchestrator_role}` | `tddy_changeset_format::session_metadata::…` |
| `read_changeset_on`, `write_changeset_on`, `changeset::{read_session_stack, resolve_stack_node_branch, link_work_item_to_session, WorkQueueGraph}` | `tddy_changeset_api::api::store::…` |
| `changeset::{AssignedPr, BadgeTone, Changeset, GithubPrStatus, GroupStack, LinkedSession, MergeMethod, PrInternalStatus, WorkItem, WorkItemFile, WorkItemGroup, WorkQueue}`, `Changeset` | `tddy_changeset_format::changeset::…` |
| `unified_session_dir_path`, `session_lifecycle::{unified_session_dir_path, validate_session_id_segment}` | `tddy_changeset_format::session_lifecycle::…` |
| `work_queue_store::{WorkQueueRecord, WorkQueueStore, WorkQueueStoreError}` | `tddy_changeset_format::work_queue_store::…` |
| `session_work_queue::{SessionWorkQueues, WORK_QUEUE_FILE, NO_WORK_QUEUE_HINT}` | `tddy_changeset_format::session_work_queue::…` |
| `pending_question::*`, `agent_activity::*`, `orchestration_mark::OrchestrationMark` | `tddy_changeset_format::…`, the same module |
| `AgentIdError`, `SessionAgentRecord` | `tddy_changeset_format::session_agent::…` |
| `base_sync::BranchBaseSync` | `tddy_session_worktree_api::api::base_sync::BranchBaseSync` |
| `toolcall::lsp::LspQuery` | `tddy_toolcall_api::api::lsp::LspQuery` |

Comments and doc links that say `tddy_core::…` (`work_queue/{ports,queue_changes}.rs` hold nothing else) follow the same table. Where a file already imports from the owner, join the two `use` lines.
Two traps: `WorkQueueGraph` is a trait, so a file that calls `base_ref_for_spawn` or `topo_order` needs it in scope from its new path; and `SessionMetadata` and its readers are in two crates.

### The three uses of `tddy_core::testing`

`execute_tool_acceptance.rs`, `repoint_local_gh_token.rs` and `tool_call_log_acceptance.rs` build a record with `a_session_metadata()` and write it at once. The builder is a cargo feature of
`tddy-changeset`, which these suites may not depend on. Each becomes one call:

```rust
tddy_changeset_api::api::session_metadata::write_initial_tool_session_metadata_on(
    &tddy_fs_testing::DiskFs,
    &session_dir,
    InitialToolSessionMetadataOpts { project_id, repo_path, ..Default::default() },
)
```

The session id is the directory's name, as in the three suites, and the status is `active`, as the builder's. Only the two timestamps differ (now, not `2026-01-01`), and none of the three suites
reads them. About 60 other files use the builder, so it is not moved for three.

### The files

| `src/` | Files | Names |
|---|---|---|
| `catalog` | 1 | `subagent_row` |
| `.` | 1 | `code_navigation` |
| `exec_tool` | 19 | `automation_runner`, `base_freshness`, `lsp_roots`, `notification_relay`, `orchestrator_reach`, `path_access`, `ports`, `project_home`, `project_home_remote`, `project_home_session_follow`, `project_home_watches`, `role_guard`, `session_files`, `session_messages`, `task_tools`, `watch_events`, `watch_wake`, `work_item_git_tools`, `work_queue_tools` |
| `exec_tool/project_home` | 9 | `answer`, `automations`, `caller`, `daemon_home`, `lifecycle`, `listing`, `notify`, `port`, `turn` |
| `exec_tool/session_messages` | 2 | `inbox_watch`, `remote_recipient` |
| `exec_tool/work_item_git_tools` | 2 | `git_work`, `item_git_legs` |
| `exec_tool/work_item_git_tools/git_work` | 3 | `land_ops`, `node_ops`, `queue_ports` |
| `exec_tool/work_item_git_tools/group_legs` | 2 | `member_worktree_leg`, `spawn_leg` |
| `exec_tool/work_queue_tools` | 6 | `group_ops`, `item_file_ops`, `ops`, `queue_legs`, `stack_tools`, `tests` |
| `exec_tool/work_queue_tools/group_ops` | 1 | `status_rows` |
| `exec_tool/work_queue_tools/ops` | 3 | `annotation_edits`, `delete_cleanup_unit_tests`, `waves_ops` |
| `project` | 1 | `project_sessions` |
| `work_queue` | 27 | `add_work_item_unit_tests`, `annotations`, `blocking_lane`, `branch_legs`, `branch_reads`, `commit_flow`, `item_files`, `item_writes`, `land`, `lineage`, `links`, `move_activity`, `ports`, `pr_status`, `project_stacks`, `project_stacks_unit_tests`, `pull_base_rpc`, `queue_changes`, `queue_watch`, `repoint_rpc`, `schedule_watch`, `scripted_engine`, `session_file_source`, `stack_follow`, `status_stream`, `status_stream_wake_unit_tests`, `work_queue_queries` |
| `work_queue/land` | 1 | `tests` |
| `work_queue/schedules` | 3 | `evaluate`, `facts`, `mod` |

`tests/` (27): `cross_host_answer_wait_acceptance`, `execute_tool_acceptance`, `fs_port`, `link_stack_node_rpc_acceptance`, `project_home_answer_permission_acceptance`, `project_home_answer_question_acceptance`, `project_home_read_only_exec_tools_acceptance`, `project_home_turn_control_acceptance`, `project_update_delete_acceptance`, `repoint_local_gh_token`, `session_agent_roster_acceptance`, `session_display_name_acceptance`, `session_follow_acceptance`, `spawn_capable_session_tools_acceptance`, `spawner_read_scope_acceptance`, `start_session_tool_acceptance`, `stream_execute_tool_acceptance`, `support/mod`, `task_tools_acceptance`, `terminate_session_acceptance`, `tool_call_log_acceptance`, `work_item_annotations_rpc_acceptance`, `work_item_lifecycle_status_rpc_acceptance`, `work_item_links_rpc_acceptance`, `work_queue_land_rpc_acceptance`, `work_queue_lineage_rpc_acceptance`, `work_queue_schedules_rpc_acceptance`.

No suite moves, and no test is renamed or lost.

### Manifests

- `BUILD.bazel`: `//packages/tddy-core` goes, `//packages/tddy-session-store/api:api` comes.
- `Cargo.toml`: both `tddy-core` lines go (the dependency, and the dev-dependency with `features = ["testing"]` and its comment); `tddy-session-store` comes. `Cargo.lock` by `//:crates_repin`.
- Docs at wrap: `docs/architecture.md:57` names `tddy_core::read_session_metadata`.

### Gates

`grep -rn 'tddy_core\|tddy-core' packages/tddy-daemon-rpc/{src,tests,BUILD.bazel,Cargo.toml}` finds nothing. Then `rustfmt --check`, a `-Dwarnings` build, the tests of `tddy-daemon-rpc` and its three
`whole` parts, the guard, and a comparison of test names before and after.

## Decisions

- **A PR of its own.** n84a says why.
- **The name's owner, not the nearest re-export.** `tddy_changeset_api::api` re-exports the modules of the format library; the values are still named in the library, as the code of this crate that is already
  off `tddy-core` does.
- **The three suites write their record through the interface** and not through a builder moved to `tddy-changeset/fixtures`.
- **No hand move.** Nothing changes place.
- **Contract self-review.** With P128 deleted, `guard_test` fails on `tddy-daemon-rpc` → `tddy-core`, and on `tddy-daemon-rpc` → `tddy-coding-agent-specs`, which n84a's contract deletes and its
  implementation cuts; on no other edge. The other three tests of `//tools/flat-dependencies:all` pass. Nothing was compiled. The row is no cascade.
