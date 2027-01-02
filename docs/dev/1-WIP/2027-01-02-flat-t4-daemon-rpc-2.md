# flat-t4 n84a: the daemon's RPC handlers off the coding-agent specs, and the seams P128 needs (#flat-t4 84a)

**Type**: Refactor
**Complexity**: 4/5 (P126: 3, the P128 seams: 4)
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-rpc` reads the host's coding agents through the interface `tddy-coding-agent-specs/api`, and no longer names the crate that loads them.
- Everything `tddy-daemon-rpc` takes from `tddy-core` that is more than a name gets an owner it may depend on: three moves into `tddy-changeset`'s
  interface and format library, and ports for the worktree's git work, for naming a session and for the language-server executor.
- The five `work_queue/` files that reach `tddy-session-activity` through re-exports of `tddy-session-lifecycle` ask the `SessionRecords` port instead.
- What a call answers, every refusal, every record written and the git commands run stay as they are.

## Rows cut

| Row | From | To |
|---|---|---|
| P126 | `tddy-daemon-rpc` | `tddy-coding-agent-specs` |

P128 (`tddy-daemon-rpc` → `tddy-core`) is cut by n84b, `feature/flat-t4/daemon-rpc-3`, which is built on this node.

## Why two PRs

P128 is 81 files in `src/` and 28 in `tests/`. About 100 of them change a path and nothing else. The rest is design: five ports or moves, in six
other crates. In one PR the design would be hidden among the path changes, and the path changes would hold the design back while the `#queue-truth` PRs
edit the same files. Split, this node is reviewed on its own, and n84b is made in one pass after the last of those PRs, from a fixed mapping.
More than two would gain nothing: P128 falls only when its last name is gone, so no part of n84b cuts a row on its own.

## What was verified on `f6b928d11` (#1713 on master `a567c9923`)

### Uses of `tddy-coding-agent-specs`

| File | Uses | Treatment |
|---|---|---|
| `src/catalog/agent_rows.rs` | `CodingAgentRegistry::load` on every `ListAgents` | § 1, `HostCodingAgents::listed_from` |
| `src/catalog/agent_rows.rs`, its unit test | `CodingAgentRegistry::builtin` | `tddy_session_lifecycle::test_util::builtin_coding_agents(&disk_fs())`, then `.agents()` |
| `src/catalog/subagent_row.rs` | two `&CodingAgentRegistry` parameters | `&dyn CodingAgents`; `catalog/ports.rs:199` passes `self.agents.coding_agents.agents()` |
| `src/exec_tool/project_home.rs` | `empty_coding_agents()` | `&NoCodingAgents`; the function goes |
| `src/exec_tool/project_home_start_options.rs`, `project_home/answer.rs` | `Capability` | the api's |
| `src/exec_tool/project_home/turn.rs` | `TurnInputSlot` | the api's |
| `tests/agent_catalog_acceptance.rs` | `CodingAgentRegistry::builtin_cached` | as the unit test; the suite stays |
| `tests/session_agent_replacement_acceptance.rs` | `CodingAgentRegistry::builtin`, `claude_tools` | the suite goes to `whole/coding-agent-tests` (M5) |

The methods called on `launch.coding_agents.agents()` (`exec_tool/{automation_runner,orchestrator_reach,project_home_start_options}.rs`) name no crate and stay.
The library part `tddy-coding-agent-specs/launch` (n55c), which the map lists for n84, is not needed: nothing here parses or renders a spec.

### The part of `tddy-core` that is more than a name

| Name | Owner | Users in `tddy-daemon-rpc` | Treatment |
|---|---|---|---|
| `repo_root_for_session` | `tddy-changeset/src` | 7 files | M1 |
| `session_github_source` | `tddy-changeset/src` | `work_queue/repoint_rpc.rs`, `tests/repoint_local_gh_token.rs` | M2 |
| `session_work_queue_files` | `tddy-changeset/src` | `work_queue/item_files.rs`, `exec_tool/work_queue_tools/{ops,item_file_ops}.rs`, `ops/delete_cleanup_unit_tests.rs` | M3 |
| `session_display_name::rename_session` | `tddy-changeset/src` | `exec_tool/project_home/lifecycle.rs` | § 2, the port `SessionNames`, which exists |
| `base_sync::{resolve_base_sync_refs, compare_base_sync_refs, branch_base_sync}` | `tddy-session-worktree/src` | `work_queue/{branch_legs,pull_base_rpc}.rs` | § 3 |
| `resolve_chain_base_ref_off_worker`, `SpawnedBranch` | `tddy-session-worktree/src` | `work_queue/branch_reads.rs` | § 3 and M4 |
| `resolve_persisted_worktree_integration_base_for_session_with_ssh_env`, `setup_worktree_for_session_with_integration_base_and_ssh_env` | `tddy-session-worktree/src` | `exec_tool/project_home/lifecycle.rs` | § 3 |
| `toolcall::lsp::lsp_executor` | `tddy-toolcall/src` | `exec_tool/lsp_roots.rs` | § 4 |

Every other name of `tddy-core` used here already lives in a library, a contract or an interface. n84b lists them.

### The five `work_queue/` files

They are not uses of either row: they take `session_reader::DaemonSessionListing` and `session_list_enrichment::work_queue_json_of` through
`tddy_session_lifecycle`, so they stand on P146 and hide an edge to `tddy-session-activity` that P303 (n81) has to remove. They are fixed here (§ 5) because
P128 edits all five anyway and the port they need exists. No row falls with them.

## Boundaries

- Edges gained by `tddy-daemon-rpc`, all to interfaces: `tddy-coding-agent-specs/api`, `tddy-changeset/api` (a test edge now), `tddy-toolcall/api`.
- Other edges gained: `tddy-session-worktree/api` → `tddy-git/api`, `tddy-git-exec/contract`;
  `tddy-agent-launch` → `tddy-changeset/api`, `tddy-session-worktree/api`; `tddy-session-lifecycle` → `tddy-session-worktree/api`, `tddy-toolcall/api`;
  `whole/wiring-tests` → `tddy-changeset/format`.
- `tddy-session-lifecycle` builds the three implementations through `tddy-core`, on its own row P286. **ADD TO n80 SCOPE:** hand them in from the wiring.
- No new crate, external crate, allowlist row, or re-export of a moved name at its old path.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, `tddy-tool-engine`, `tddy-work-queue` beyond one comment.

## Placement

**Streak:** `#flat-t4`, node 84, first of two
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/daemon-rpc-2`

## Dependencies

- #1713 (n83) lands first: this branch is cut from its head `f6b928d11`. Once it is on master, `git rebase --onto origin/master f6b928d11`.
- n55, n58 and n59, which the map names, are on master.

Shared files with the PRs in flight:

| PR | Shared files |
|---|---|
| #1702 (`#queue-truth` 6) | `exec_tool.rs`, `families.rs`, `work_queue.rs`, `exec_tool/work_queue_tools/ops.rs` |
| #1703 (`#queue-truth` 7) | `exec_tool.rs`, `families.rs`, `work_queue.rs` |
| #1705 (`#queue-truth` 9) | `exec_tool.rs`, `families.rs`; `tddy-changeset/api/mod.rs`, `tddy-changeset/format/src/lib.rs` |
| #1699 (`#queue-truth` 3) | `exec_tool/work_queue_tools/ops.rs` |

Each overlap is a field, a constructor line or a `mod` line.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `tools/flat-dependencies/allowlist/P126.json` is deleted.
- [x] `//tools/flat-dependencies:all` with the row gone: see `## Decisions`, contract self-review.
- No stubs are pushed.

## Green wave

One run, one commit per step, each of which builds on its own: M1, M2, M3, M4 with § 3, § 2, § 4, § 5, then § 1 with M5, which cuts P126.

## Plan

### 1. The host's coding agents through the interface (P126)

`LaunchKind` (with `name` and `Display`) and `DeclaredSessionType` move from `tddy-coding-agent-specs/src/session.rs` to a new `api/session_type.rs`, bodies unchanged:

```rust
pub enum LaunchKind { AgentCli, TddyCoder }
impl LaunchKind { pub fn name(self) -> &'static str; }
pub struct DeclaredSessionType { pub session_type: String, pub launch: LaunchKind, pub label: String, pub tool_id: String }
```

The port `api::CodingAgents` gains one method:

```rust
/// Every session type this host's tool files declare, ordered by session type.
fn session_types(&self) -> Vec<&DeclaredSessionType>;
```

Its three implementations: `CodingAgentRegistry` (its inherent method), `NoCodingAgents` (none), and the test double `OnlyClaude` in
`tddy-session-agents/src/usage_registration.rs` (none).

In `tddy-agent-launch/src/spec_launch.rs`, beside `agents_shared`:

```rust
impl HostCodingAgents {
    /// The coding agents the tool files under `tools_dir` declare now, read again on each call.
    pub fn listed_from(&self, fs: &dyn Fs, tools_dir: &Path) -> Result<Arc<dyn CodingAgents>, RegistryError>;
}
```

Its body is today's `CodingAgentRegistry::load(fs, tools_dir)`. `ListAgents` reads the files on every call and goes on doing so; answering from the registry
the host loaded at start would be a change of behaviour. The refusal stays `load the coding agent tools: {e}`.

| Signature after | Callers |
|---|---|
| `listed_agents(fs, config, tddy_data_dir, model_registry, coding_agents: &HostCodingAgents)` (5 parameters) | `catalog/ports.rs:55` |
| `session_type_infos(&dyn CodingAgents)`, `agent_info(&dyn CodingAgents, String, String)` | `catalog/agent_rows.rs` |
| `start_choices(routing: &PeerRouting, agents: &dyn CodingAgents) -> StartChoices` | `exec_tool/project_home.rs:316`, `tddy-session-lifecycle/src/connection_service/daemon_rpc_handler.rs:294` |

`LaunchKind` is named outside the crate in `tddy-agent-launch/src/{harness_from_spec,harness_profile_start,start_request_checks}.rs` and
`tddy-coder/src/run.rs`; inside it in `registry.rs`, `session.rs`, `lib.rs` and `tests/antigravity_spec_acceptance.rs`. All of them name the api's. The crate's
`lib.rs` drops both names from its `pub use session::{…}`.

### 2. Naming a session through `SessionNames`

The port and its implementation `RecordedSessionNames` exist. `DaemonSessionHost` builds one in `svc_activity_ports.rs:97`; that expression becomes

```rust
pub fn session_names(&self) -> Arc<dyn SessionNames>;
```

on `DaemonSessionHost`, read there and in `ExecToolRpcHandler::from_host`, which hands it on in `ProjectHomeHost` and `DaemonProjectHome` as
`session_names`. `lifecycle.rs` calls `names.rename(&session_dir, &display_name)` in the same `spawn_blocking`; the error text is the same value's.

### 3. The worktree's git work, as a port

New `tddy-session-worktree/api/session_worktree_git.rs`:

```rust
/// The branch a session is being spawned on: the repository, the work item, and the new branch's name.
#[derive(Debug, Clone, Copy)]
pub struct SpawnedBranch<'a> { pub repo_root: &'a Path, pub work_item_id: &'a str, pub new_branch_name: &'a str }

/// The parent a spawned branch's base is resolved from.
pub struct ChainBaseQuestion<'a> { pub sessions_base: PathBuf, pub work_queue_parent: Option<String>, pub spawned: SpawnedBranch<'a> }

/// The session whose worktree is made again, and the ssh environment its fetches run with.
pub struct RestoredWorktree<'a> { pub session_dir: &'a Path, pub main_repo: &'a Path, pub ssh_env: &'a GitRemoteSshEnv }

/// The git work on session worktrees a caller asks for with the git it holds.
#[async_trait]
pub trait SessionWorktreeGit: Send + Sync {
    /// Resolve both sides of the comparison to a ref name and a commit.
    fn base_sync_refs(&self, git: &GitProgram, plumbing: &dyn GitPlumbing, repo_root: &Path, branch: &str, base_branch: &str) -> Result<BaseSyncRefs, String>;
    /// Compare two resolved refs.
    fn compare_base_sync(&self, git: &GitProgram, plumbing: &dyn GitPlumbing, repo_root: &Path, refs: &BaseSyncRefs) -> Result<BranchBaseSync, String>;
    /// The chain base of a spawned branch, resolved on the blocking pool.
    async fn chain_base(&self, git: GitProgram, plumbing: Arc<dyn GitPlumbing>, asked: ChainBaseQuestion<'_>) -> Result<Option<String>, String>;
    /// Make the session's worktree again, from the integration base its record names.
    fn restore_worktree(&self, git: &GitProgram, plumbing: &dyn GitPlumbing, restored: RestoredWorktree<'_>) -> Result<PathBuf, String>;
}
```

Git is passed on each call, not held: these callers resolve it per use and refuse by name when the host has none (`resolved_git`, `installed_host_git`), and
that order must stay. This is why the existing `SessionWorktrees`, which holds its git and takes no ssh environment, does not serve.

New `tddy-session-worktree/src/session_worktree_git.rs`: `pub struct HostSessionWorktreeGit { pub fs: Arc<dyn Fs> }`, each method one call on the function of
the table above; `restore_worktree` is the two calls of `lifecycle.rs:202-218` in their order.

`DaemonSessionHost::session_worktree_git() -> Arc<dyn SessionWorktreeGit>` builds it over the host's `fs`. Callers:

| File | After |
|---|---|
| `work_queue/branch_legs.rs` | `base_sync_through_cache` takes `worktrees: &dyn SessionWorktreeGit` as its first parameter (6) |
| `work_queue/pr_status.rs` | `base_sync_leg` clones the handler's port into its blocking closure |
| `work_queue/pull_base_rpc.rs` | `base_sync_refs` then `compare_base_sync`, uncached, which is the whole body of `branch_base_sync` |
| `work_queue/branch_reads.rs` | `chain_base` |
| `exec_tool/project_home/lifecycle.rs` | `restore_worktree`, in the same `spawn_blocking` |

### 4. The language-server executor as a lookup

In `tddy-toolcall/api/lsp.rs`:

```rust
/// Finds the language-server executor of this process, when one is registered by the time of the call.
pub type LspExecutorLookup = Arc<dyn Fn() -> Option<Arc<dyn LspExecutor>> + Send + Sync>;
```

`mount_host.rs:714` registers the executor after the handlers are built, so the handler is given the lookup and not its answer.
`DaemonSessionHost::lsp_executor_lookup() -> LspExecutorLookup` returns `Arc::new(tddy_core::toolcall::lsp::lsp_executor)`. `ExecToolRpcHandler` and
`DaemonLspRoots` hold it, and `warm(lookup: &LspExecutorLookup, root: PathBuf)` asks it. With none registered, nothing is warmed, as today.

### 5. The five `work_queue/` files ask `SessionRecords`

`WorkQueueRpcHandler` gains `session_records: Arc<dyn SessionRecords>` from `host.session_records()`, which the exec-tool handler already takes.

| File | Before | After |
|---|---|---|
| `branch_reads.rs:146`, `pull_base_rpc.rs:124` | `&DaemonSessionListing::new(fs, live)` | `&*records.branch_claims(live)` |
| `item_writes.rs:96` and `:201`, `repoint_rpc.rs:193`, `work_queue_queries.rs:350` | `session_list_enrichment::work_queue_json_of(&self.fs, &session_dir)` | `self.session_records.work_queue_json(&session_dir)` |

`HostSessionRecords` answers both with the same two functions over the same `fs`.

### Hand moves

`git mv` and the Edit and Write tools. Bodies, doc comments, derives and field order stay; only paths change. None is over 15 files, so none is a repro case
for the engine session.

**M1. `repo_root_for_session`, 14 files.** From `tddy-changeset/src/session_metadata.rs` to `tddy-changeset/api/session_metadata.rs`;
`crate::read_changeset_on` becomes `super::store::read_changeset_on`. It leaves `tddy-changeset/src/lib.rs`'s `pub use session_metadata::{…}`. Callers,
re-pointed to `tddy_changeset_api::api::session_metadata::repo_root_for_session`:

- `tddy-daemon-rpc/src/`: `exec_tool/work_queue_tools/queue_legs.rs`, `work_queue/{project_stacks,repoint_rpc,lineage,commit_flow,pull_base_rpc,status_stream}.rs`, and a doc link in `work_queue/pr_status.rs`
- `tddy-agent-launch/src/claude_cli_tmux.rs`
- `tddy-session-lifecycle/src/connection_service/{svc_reattach_live_tmux_tabs,svc_terminal_ports/recorded_worktree}.rs`
- `tddy-changeset/tests/session_repo_root_resolution_acceptance.rs`: the suite stays and names `tddy_changeset::api::…`. Its four tests are
  `prefers_the_repo_path_recorded_in_the_changeset`, `falls_back_to_the_session_metadata_repo_path_when_the_changeset_records_none`,
  `resolves_the_repo_path_from_the_session_metadata_when_the_session_has_no_changeset_file` and
  `resolves_no_repo_root_when_neither_the_changeset_nor_the_session_metadata_records_one`.

**M2. `session_github_source.rs`, 10 files.** Whole, from `tddy-changeset/src/` to `tddy-changeset/api/`; `crate::WorkflowError` becomes
`tddy_session_store_api::api::error::WorkflowError`. It cannot go to the format library, which names no `WorkflowError`. `mod.rs` gets `pub mod session_github_source;`, `src/lib.rs` loses the `mod` and the `pub use`. Callers: `repoint_rpc.rs`,
`tests/repoint_local_gh_token.rs`; `tddy-agent-launch/src/{session_acting_identity,start_request_checks,start_request_checks_unit_tests}.rs`;
`tddy-session-lifecycle/tests/tool_session_local_gh.rs`. Its inline tests use `tddy-fs-testing`, which an `:api` target's unit tests cannot be given
(`dev_crates` takes third-party crates only), so they become `tddy-changeset/tests/session_github_source.rs` with their names unchanged:
`a_session_whose_start_named_no_source_reads_as_none`, `a_recorded_source_survives_a_write_and_a_read`,
`the_record_is_kept_beside_the_session_metadata_and_never_inside_it`.

**M3. `session_work_queue_files.rs`, 10 files.** Whole, from `tddy-changeset/src/` to `tddy-changeset/format/src/`, beside `session_work_queue`: it has its own error type and needs only the
`Fs` port and `tddy-workflow`, both dependencies of the library. Callers, re-pointed to `tddy_changeset_format::session_work_queue_files`: the four of the table
above, `whole/wiring-tests/tests/work_item_git_tools_acceptance.rs`, `tddy-changeset/tests/work_queue_files_store_acceptance.rs` (stays; its 13 tests are unchanged), and the comment in
`tddy-work-queue/rules/src/item_files.rs`.

**M4. `SpawnedBranch`, 8 files.** From `tddy-session-worktree/src/session_chain.rs` to the api module of § 3. Callers:
`tddy-agent-launch/src/supervised_start_checks.rs`, `work_queue/branch_reads.rs`, `tddy-session-worktree/src/{chain_base_off_worker,session_chain,lib}.rs`, and
`tddy-session-worktree/whole/wiring-tests/tests/{chain_base_off_worker,unified_chain_base_resolution}.rs`.

**M5. `session_agent_replacement_acceptance.rs`, 1 file.** `git mv` from `tddy-daemon-rpc/tests/` to `tddy-daemon-rpc/whole/coding-agent-tests/tests/`. It tests the real allowlist the launch
renders, which is the implementation. That part holds every dependency it names, in both manifests. Its 16 tests:

`withdraws_every_tool_any_attached_agent_replaces`, `keeps_a_tool_withdrawn_while_any_agent_still_replaces_it`,
`restores_a_tool_once_the_last_agent_replacing_it_is_detached`, `accepts_two_agents_that_both_replace_the_shell_tool`,
`replacing_shell_no_longer_grants_the_session_action_tools`, `keeps_the_native_bash_family_unreachable_when_shell_is_replaced`,
`keeps_the_native_edit_family_unreachable_when_write_is_replaced`, `accepts_an_agent_that_replaces_a_tool_it_cannot_serve_itself`,
`refuses_a_replacing_agent_on_a_session_whose_tools_it_cannot_reach`, `refuses_a_replacing_agent_on_a_workspace_session_no_agent_works_in`,
`accepts_a_non_replacing_agent_on_a_non_managed_session`, `launches_a_resumed_session_without_the_tools_its_roster_replaced`,
`launches_a_session_with_no_agents_holding_every_tool`, `accepts_a_replacing_agent_on_a_split_sessions_codebase_half`,
`accepts_a_replacing_agent_on_a_split_sessions_agent_half`, `launches_a_split_session_without_the_tools_its_roster_replaced`.

### Manifests

- `tddy-daemon-rpc/BUILD.bazel`: `tddy-coding-agent-specs` becomes its `/api:api`; `tddy-changeset/api:api` goes from `dev_deps` to `deps`; `tddy-toolcall/api:api` is added. `Cargo.toml` keeps its
  `tddy-coding-agent-specs` line (a manifest names the implementation's package for an interface) and gains `tddy-changeset` and `tddy-toolcall`.
- `tddy-session-worktree/api/BUILD.bazel`: `tddy-git/api:api`, `tddy-git-exec/contract`, and `proc_macro_crates = ["async-trait"]`.
- The edges of § Boundaries, in both manifests. `Cargo.lock` by `//:crates_repin`.
- Docs at wrap: the architecture pages of `tddy-changeset`, `tddy-session-worktree`, `tddy-coding-agent-specs` and `tddy-daemon-rpc`.

### Gates

Build-only pass over the test targets of `tddy-coding-agent-specs`, `tddy-changeset`, `tddy-session-worktree`, `tddy-toolcall`, `tddy-agent-launch`, `tddy-session-lifecycle`,
`tddy-session-agents`, `tddy-coder`, `tddy-daemon-rpc` and its three `whole` parts; then their tests, the guard, and a comparison of test names before and after.

For the builder: no function over 7 parameters, a type alias for an `Arc<dyn Fn…>` in a signature, and a new `#[cfg(test)] mod` at the end of its file.

## Decisions

- **Two PRs, n84a and n84b.** See § Why two PRs. Alternative: one PR of about 150 files.
- **hand move (operator, engine under investigation)**: M1, M2, M3, M4, M5, and `LaunchKind` with `DeclaredSessionType` (§ 1).
- **The five `work_queue/` files are fixed here**, though they stand on P146 and not on P126 or P128.
- **`session_types` joins `CodingAgents`** instead of a second trait: it has three implementations, and none has a reason to answer differently.
- **`listed_from` on `HostCodingAgents`** instead of a new injected port: the catalogue already holds `HostCodingAgents`, so no host can lack it. It leans on P122, which n86 cuts; n86 turns it
  into a port with the rest of `HostCodingAgents`.
- **A new port for the worktree's git work**, not more methods on `SessionWorktrees`: that one holds its git and has a test double in `tddy-telegram-control` that needs none of this.
- **The executor lookup goes through the host** although `tddy-tool-engine` holds the same executor: reading it there would add a use to P151, which n85 cuts.
- **The constructions stay in `tddy-session-lifecycle`** until n80, as the `SessionNames` adapter did in n59.
- **Contract self-review.** With P126 deleted, `guard_test` fails on `tddy-daemon-rpc` → `tddy-coding-agent-specs` and on no other edge; the other three
  tests of `//tools/flat-dependencies:all` pass. Nothing was compiled: the signatures are copied from the code or written against it, and the builder's
  first build is their check. The row is no cascade: each of its uses has a treatment above.
