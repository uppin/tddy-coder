# Flat dependencies, tranche 4 node 9 (SE2): session-worktree api, subagent-worktree ports, work-queue tests and docs

**Type**: Refactor
**Complexity**: 4/5

## Responsibility

Eight deep → deep edges are cut. Afterwards each caller depends on an `:api` (values and port traits), a contract, or
its own test support, and the wiring passes in each implementation. No behaviour changes, and no test is weakened.

- **`tddy-session-worktree/api`** (new). It holds the `HeadReader` port, which replaces the presenter's direct call
  of `read_head_commit_on`. The implementation `FsHeadReader` stays in `tddy-session-worktree`, because it reads the
  filesystem. C2 will extend this api for its callers (see Boundaries).
- **`tddy-subagent-worktree/api`** gains the conversation layout constant, `WORKTREE_CHANGE_KEY`, and a
  `ConversationCalls` port. That port is the per-call conversation rule in two phases: `prepare` picks the root and
  creates the worktree for a mutating call, and `finish` commits the call and merges the change into its result. The
  daemon sandbox calls the port and no longer runs git itself. The implementation `GitConversationCalls` stays in
  `tddy-subagent-worktree`.
- **Work-queue `docs`** is pure path math over `tddy_workflow::session_artifacts_root`, so it moves to the
  `tddy-workflow` contract, which already holds the artifact layout. `tddy-work-queue` re-exports it at `docs`.
- **`count_divergence`** is one `git rev-list --left-right --count` call. It moves to `tddy-git`, the plumbing crate
  that both callers already depend on. `tddy-session-worktree` re-exports it at `base_sync::count_divergence`.
- **Action discovery.** The session catalog calls `list_action_summaries_on` through a new `ActionSummaryLister` port in
  `tddy-session-store/api`, with `FsActionSummaryLister` as the implementation.
- **Test-only rows.** The twelve `pr_stack_*` suites in `tddy-workflow-recipes` and their `common` module use only
  `tddy-work-queue`, so they move into `tddy-work-queue/tests`. One tool-engine test and the two catalog suites need a
  second real module. The tool-engine test moves into the existing `tddy-tool-engine/whole/wiring-tests` part, and the
  catalog suites into a new `tddy-session-catalog/whole/wiring-tests` part.

## Rows cut

P163 tddy-daemon-sandbox→tddy-subagent-worktree · P175 tddy-discovery→tddy-subagent-worktree ·
P217 tddy-presenter→tddy-session-worktree · P276 tddy-session-files→tddy-work-queue ·
P396 tddy-work-queue→tddy-session-worktree · P521 tddy-session-catalog→tddy-session-store ·
T45 tddy-tool-engine→tddy-work-queue · T51 tddy-workflow-recipes→tddy-work-queue.

**P514 tddy-session-actions→tddy-session-store stays** in the allowlist, byte-identical (see Decisions).

## Boundaries

- Error texts, result JSON and log targets are unchanged. Every moved item keeps its old public path through a
  re-export.
- Deep callers that already reach the implementation through an existing row construct it there for now: `tddy-coder`
  and `tddy-bsp` through `tddy-core` (P77, P50), and `tddy-agent-launch` through `tddy-subagent-worktree` (P32). The
  nodes that own those rows move the construction into wiring.
- **What C2 adds to `tddy-session-worktree/api`.** C2 uses `HeadReader` for `tddy-daemon-livekit`
  (`session_room.rs:66`), `tddy-daemon-sandbox` (`jail_host_bridge.rs:140`, `:180`) and `tddy-session-activity`
  (`hook_reports.rs`). It also adds:
  - a `BaseRefs` port over `resolve_default_integration_base_ref(_with_remote)`, `detect_default_remote_name`,
    `resolve_persisted_worktree_integration_base_for_session(_with_ssh_env)` and
    `validate_chain_pr_integration_base_ref`;
  - a `WorktreeSetup` port over `setup_worktree_for_session_with_integration_base(_and_ssh_env)`;
  - the base-sync values `BaseSyncRefs` and `BranchBaseSync`, with a port over `resolve_base_sync_refs`,
    `compare_base_sync_refs` and `branch_base_sync`;
  - the path value `worktree_dir`.
- **What HL1 uses.** The session lifecycle's `local_exec_tools.rs:21` still calls `run_in_conversation`. HL1 (P310)
  moves it onto `ConversationCalls` and `layout::SUBAGENT_WORKTREES_DIR`.
- The tool engine still runs inside the daemon sandbox (`conversation_tool.rs:12`, row P164, TE1). This node puts
  only the conversation rule behind a port.

## Dependencies

- **C1 #1539** (`feature/flat-t4/core-repoint`) re-points `tddy-work-queue` off `tddy-core`. Files shared with it:
  `packages/tddy-work-queue/{BUILD.bazel,Cargo.toml,src/chain_health_reads.rs}`,
  `packages/tddy-session-files/{BUILD.bazel,Cargo.toml}` and `Cargo.lock`. The moved T51 suites name
  `tddy_changeset_api` and `tddy_session_store_api`, so they need C1's two new `tddy-work-queue` deps
  (`//packages/tddy-changeset/api:api`, `//packages/tddy-session-store/api:api`). If #1539 has not landed, add the same
  two lines.
- **LK1 #1546** (`feature/flat-t4/livekit-api`) reshapes `tddy-session-catalog` (`read.rs`, `populate.rs`, `lib.rs`,
  `BUILD.bazel`) and `tddy-bsp/src/service.rs`. Do step 6 on a master that already contains #1546 whenever possible.
- **GH1** (P392 `tddy-work-queue`→`tddy-git`): after step 5, work-queue calls one more `tddy-git` function,
  `count_divergence`, and GH1's port has to cover it.
- **AC1** (P537 `tddy-session-store`→`tddy-actions`) must land before P514 can be cut (see Decisions).

## Plan

All file:line references are to master `d9d2da8b9`. "Stand-in" means the Cargo.toml convention in
`packages/tddy-presenter/Cargo.toml:16-21`: an `:api` has no Cargo package, so the implementation's line stays with a
comment saying it stands in for the `:api`. A Cargo line is deleted only when no edge to that crate remains.

### 1. `tddy-session-worktree/api` and P217

1a. Create `packages/tddy-session-worktree/api/` with three files:
  - `BUILD.bazel`: `tddy_rust_api(crate_name = "tddy_session_worktree")`, with no crates and no deps.
  - `lib.rs`: `#[path = "mod.rs"] pub mod api;`, modelled on `packages/tddy-subagent-worktree/api/lib.rs`.
  - `mod.rs`: `pub mod head;`.

  `api/head.rs`:
  ```rust
  pub trait HeadReader: Send + Sync {
      fn read_head_commit(&self, worktree_root: &std::path::Path) -> String;
  }
  ```
  It replaces `pub fn read_head_commit_on(fs: &dyn tddy_fs_contract::Fs, worktree_root: &Path) -> String`
  (`packages/tddy-session-worktree/src/git_head.rs:30`). Copy that function's doc comment, including the "empty when
  unresolvable" contract.

1b. Make `packages/tddy-session-worktree` an implementation of the api:
  - `BUILD.bazel`: add `has_api = True`.
  - `src/lib.rs`: add `pub use tddy_session_worktree_api::api;`.
  - `src/git_head.rs`: add `pub struct FsHeadReader { fs: std::sync::Arc<dyn tddy_fs_contract::Fs> }`, with
    `pub fn new(fs: Arc<dyn Fs>) -> Self`, and `impl HeadReader for FsHeadReader`, which calls
    `read_head_commit_on(&*self.fs, worktree_root)`.
  - Root `BUILD.bazel`: add `"tddy-session-worktree/api"` to `FLAT_DEPENDENCY_PACKAGES`, beside
    `"tddy-session-store/api"` (line 342).

1c. Presenter:
  - `state_groups.rs:82`: add the field `pub head_reader: Option<Arc<dyn HeadReader>>` to `ActivityRecorder`, and set
    `head_reader: None` in `Default` (`:104`).
  - `wiring.rs:64`: `set_agent_activity_context(&mut self, dir: PathBuf, worktree: Option<PathBuf>, source: impl
    Into<String>)` gains a last parameter `head_reader: Arc<dyn HeadReader>` and stores `Some(head_reader)`.
  - `activity.rs:23-26`: `agent_activity_head_commit` matches `(worktree, head_reader)`. When both are set it returns
    `reader.read_head_commit(worktree)`, and otherwise `String::new()`.
  - `lib.rs:29`: delete `use tddy_session_worktree::git_head;`. Import
    `tddy_session_worktree_api::api::head::HeadReader` where it is used.
  - `BUILD.bazel:12`: `//packages/tddy-session-worktree` becomes `//packages/tddy-session-worktree/api:api`.
  - `Cargo.toml:22`: stand-in.

1d. Callers of `set_agent_activity_context`:
  - `packages/tddy-coder/src/run.rs:1679` and `:3157` pass
    `Arc::new(tddy_core::git_head::FsHeadReader::new(fs.clone()))`, or the `Arc<dyn Fs>` in scope at each site. The
    path is reachable through `tddy-core/src/lib.rs:13` (`pub use tddy_session_worktree::*;`) and
    `tddy-session-worktree/src/lib.rs:9` (`pub mod git_head;`).
  - The presenter tests `presenter_impl.rs:314` and `agent_activity_stamping.rs:89` pass a test-only
    `GitRevParseHeadReader`. Define it in `src/presenter/presenter_test_recipe.rs`, which is `#[cfg(test)]` at
    `presenter/mod.rs:12-13`. It runs `tddy_workspace_bins::git_stub::command()` with `rev-parse HEAD` in the root and
    returns its trimmed stdout, or `""` on failure. Real HEAD resolution stays tested by `git_head.rs`'s own tests.

### 2. `tddy-subagent-worktree/api` additions and P175

2a. Constants:
  - Add `pub mod layout;` and `pub mod conversation_call;` to `api/mod.rs:3-5`.
  - `api/layout.rs` holds `pub const SUBAGENT_WORKTREES_DIR: &str = "tmp/subagent-worktrees";`, moved with its doc from
    `src/worktree.rs:24-26`. `src/worktree.rs:26` becomes
    `pub use tddy_subagent_worktree_api::api::layout::SUBAGENT_WORKTREES_DIR;`.
  - Move `pub const WORKTREE_CHANGE_KEY: &str = "worktreeChange";` (`src/run.rs:12-14`) to `api/change_facts.rs`.
    `src/run.rs:14` becomes `pub use tddy_subagent_worktree_api::api::change_facts::WORKTREE_CHANGE_KEY;`.

2b. `tddy-discovery` callers:
  - `src/subagent.rs:61` becomes
    `pub use tddy_subagent_worktree_api::api::change_facts::{FileCounts, LineCounts, WorktreeChange};`.
  - `src/subagent/worktree_change.rs:7` becomes
    `use tddy_subagent_worktree_api::api::change_facts::{WorktreeChange, WORKTREE_CHANGE_KEY};`.
  - `src/subagent/transcript.rs:24,57,67`: use `tddy_subagent_worktree_api::api::change_facts::WorktreeChange`.
  - The api exports these at `api/mod.rs:3` (`pub mod change_facts;`), `change_facts.rs:7` (`FileCounts`), `:15`
    (`LineCounts`) and `:27` (`WorktreeChange`). Discovery's own `api/subagent.rs:33` already imports them this way.
  - `BUILD.bazel:14`: `//packages/tddy-subagent-worktree` becomes `//packages/tddy-subagent-worktree/api:api`.
  - `Cargo.toml:11`: stand-in.

### 3. `ConversationCalls` port and P163

3a. `api/conversation_call.rs`. It uses std only, with no new crate:
```rust
pub type BoxFuture<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedCall { pub conversation_id: String, pub tool_name: String, pub root: std::path::PathBuf, pub commits: bool }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationCallRefused { UnsafeId(String), WorktreeNotPrepared { conversation: String, reason: String } }
pub trait ConversationCalls: Send + Sync {
    fn prepare<'a>(&'a self, session_worktree: &'a Path, session_id: &'a str, conversation_id: &'a str, tool_name: &'a str)
        -> BoxFuture<'a, Result<PreparedCall, ConversationCallRefused>>;
    fn finish<'a>(&'a self, session_worktree: &'a Path, session_id: &'a str, call: PreparedCall, result_json: &'a str)
        -> BoxFuture<'a, String>;
}
```
Together the two methods replace `run_in_conversation<T, F, Fut>(worktrees: &ConversationWorktrees, conversation:
&ConversationId, tool_name: &str, execute: F) -> Result<ConversationRun<T>, WorktreeError>` (`src/run.rs:53-91`)
followed by `ConversationRun::merge(&self, result_json: &str) -> String` (`src/run.rs:32`), as
`conversation_tool.rs:51-75` uses them.
- `prepare` is lines 63-76: `ToolEffect::of` (`tool_effect.rs:20`), then `existing`/`session_worktree` or `ensure`
  (`worktree.rs:118`, `:176`).
- `finish` is lines 80-88 and `merge`. It returns `result_json` untouched when `commits` is false.
- `UnsafeId` carries `UnsafeConversationId`'s `Display` text. `WorktreeNotPrepared` carries `WorktreeError`'s
  `Display` text (`worktree.rs:456`).

3b. Implementation. Add `src/conversation_calls.rs`, re-exported from `src/lib.rs`:
`pub struct GitConversationCalls { git: GitProgram, fs: Arc<dyn Fs> }` with
`pub fn new(git: GitProgram, fs: Arc<dyn Fs>) -> Self`.
- Each method builds `ConversationWorktrees::new(self.git.clone(), self.fs.clone(), session_worktree, session_id)`
  (`worktree.rs:80`) and parses the id with `ConversationId::parse` (`conversation_id.rs:24`).
- `finish` calls `worktrees.existing(&id)`. On `Some(wt)` it calls `wt.commit_changes(&call.tool_name)`
  (`worktree.rs:348`) and builds `ConversationRun { output: (), change, commit_error }.merge(result_json)`. On `None`
  or `Err`, `commit_error` is that text.
- Keep `run_in_conversation` until HL1 moves its last caller.

3c. `tddy-daemon-sandbox`:
- `conversation_tool.rs`:
  - `ToolCall` (`:15-27`): the field `git: &GitProgram` becomes `conversations: &'a dyn ConversationCalls`.
  - `execute_in_conversation` (`:33`): the empty-id branch is unchanged. Otherwise it calls `prepare`, then
    `execute_tool_with_env(&**fs, &call.root, …)`, then `finish(.., &outcome.result_json)`, and returns
    `ToolOutcome { result_json, ..outcome }`.
  - Refusals reuse `refused` (`:78`) with exactly today's texts. `UnsafeId(m)` gives `m`, and `WorktreeNotPrepared`
    gives the `:71-74` format.
  - Replace the import at `:10` with `tddy_subagent_worktree_api::api::conversation_call::*`.
- `jail_host_bridge.rs`:
  - `DaemonToolHandler.git: GitProgram` (`:94-95`) becomes `conversations: Arc<dyn ConversationCalls>`, with the doc
    "the per-call conversation rule".
  - `:152` passes `conversations: &*self.conversations`.
  - `dial_and_bridge` (`:277`) and `dial_and_bridge_with_egress` (`:315`): the parameter `git: GitProgram` becomes
    `conversations: Arc<dyn ConversationCalls>`, in the same position. The handler at `:347` takes it.
- Callers:
  - `tddy-agent-launch/src/jail_launch.rs:272` and `tab_jail_launch.rs:440` pass
    `Arc::new(tddy_subagent_worktree::GitConversationCalls::new(self.git_program()?, self.fs.clone()))`.
  - `tddy-daemon-rpc/whole/wiring-tests/tests/in_jail_conversation_acceptance.rs:346` passes the same with
    `git_stub::git_program()` and `tddy_fs_testing::disk_fs()`. Add the `tddy-subagent-worktree` dev_dep if it is
    missing.
  - The daemon-sandbox tests `sandbox_session.rs:513` and `tests/sandbox_session_stdio_acceptance.rs:164` pass an
    in-test `NoConversationCalls` whose `prepare` returns
    `Err(UnsafeId("this test runs no conversation".into()))`. The second file is macOS-only and already omits `fs`, so
    fix both arguments there.
- `sandbox_session.rs` tests:
  - `a_tool_handler` (`:548`) takes `NoConversationCalls`.
  - `a_conversations_call_runs_in_the_conversations_worktree` (`:613`) splits in two. Here it keeps a recording double:
    `prepare` returns root `<tmp>/conv-root` and `commits: true`, and `finish` wraps the result as
    `{"finished": <result_json>}`. The test asserts that `a.txt` is in `conv-root` and not in the worktree, and that
    `result["finished"]` is present.
  - The real git half moves whole, keeping its Given/Then, to
    `packages/tddy-subagent-worktree/whole/wiring-tests/tests/conversation_calls_acceptance.rs`. It drives
    `GitConversationCalls` with `tddy_tool_engine::execute_tool`, following the pattern of
    `run_in_conversation_acceptance.rs:38-56`.
- `lib.rs:75`: the test names `tddy_subagent_worktree_api::api::layout::SUBAGENT_WORKTREES_DIR`.
- `BUILD.bazel:22`: `//packages/tddy-subagent-worktree` becomes `//packages/tddy-subagent-worktree/api:api`.
  `Cargo.toml:42`: stand-in. Drop `tddy-git-exec-contract` only if nothing else uses it.

### 4. Work-queue `docs` to `tddy-workflow` (P276)

4a. `git mv packages/tddy-work-queue/src/docs.rs packages/tddy-workflow/src/pr_docs.rs`. In it,
`tddy_workflow::session_artifacts_root` becomes `crate::session_artifacts_root`. In `tddy-workflow/src/lib.rs`, add
`pub mod pr_docs;`.

4b. `tddy-work-queue/src/lib.rs:15`: `pub mod docs;` becomes `pub use tddy_workflow::pr_docs as docs;`.

4c. `tddy-session-files`:
- `src/session_context_docs.rs:25` and `src/stack_doc_attachments.rs:20-22` import from `tddy_workflow::pr_docs`.
  Session-files already depends on `//packages/tddy-workflow` (`BUILD.bazel:16`).
- Remove `//packages/tddy-work-queue` (`BUILD.bazel:15`) and `Cargo.toml:45`.

### 5. `count_divergence` to `tddy-git` (P396)

5a. Add `packages/tddy-git/src/divergence.rs` with
`pub fn count_divergence(git: &GitProgram, repo_root: &Path, base_sha: &str, head_sha: &str) -> Result<(u32, u32),
String>`.
- The body is moved from `tddy-session-worktree/src/base_sync.rs:196-225`.
- Add a private copy of `run_git` (`base_sync.rs:313-323`), keeping its error text.
- In `tddy-git/src/lib.rs`, add `mod divergence; pub use divergence::count_divergence;`.

5b. `base_sync.rs:196`: the function is replaced by `pub use tddy_git::count_divergence;`, and its internal call at
`:167` is unchanged.

5c. `tddy-work-queue/src/chain_health_reads.rs:84` calls `tddy_git::count_divergence(...)`. Update the doc comment at
`chain_health.rs:6` to the same path. Remove `//packages/tddy-session-worktree` (`BUILD.bazel:14`) and `Cargo.toml:15`.

### 6. `ActionSummaryLister` and P521

6a. In `tddy-session-store/api/session_actions.rs`, add:
```rust
pub trait ActionSummaryLister: Send + Sync {
    fn list_action_summaries(&self, session_dir: Option<&Path>, repo_root: Option<&Path>, tddy_data_dir: &Path,
        query: &DiscoveryQuery) -> Result<ActionListResult, SessionActionsError>;
}
```
It replaces `list_action_summaries_on(fs: &dyn Fs, session_dir: Option<&Path>, repo_root: Option<&Path>, tddy_data_dir:
&Path, query: &DiscoveryQuery) -> Result<ActionListResult, SessionActionsError>`
(`tddy-session-store/src/session_actions/list.rs:27`). The api reaches it at `api/mod.rs:10`, and the values are at
`session_actions.rs:41`, `:55` and `:87`.

6b. In `list.rs`, add `pub struct FsActionSummaryLister { fs: Arc<dyn Fs> }`, with `new(fs)` and an impl that calls
`list_action_summaries_on(&*self.fs, ..)`. Export it in the `pub use list::{..}` at `session_actions/mod.rs:28`.

6c. In `tddy-session-catalog`:
- `PopulateCatalogTask` (`populate.rs:21`) gains `pub actions: Arc<dyn ActionSummaryLister>`, which `:43-49` calls.
- `open_and_populate_on` (`read.rs:61`) gains `actions: Arc<dyn ActionSummaryLister>` after `build_provider`.
- `populate.rs:14`, `read.rs:16` and `store.rs:12` import `tddy_session_store_api::api::session_actions::…`. Point the
  doc links at `entry.rs:9,26` and `lib.rs:4` there too.
- `BUILD.bazel:7`: `//packages/tddy-session-store` becomes `//packages/tddy-session-store/api:api`.
  `Cargo.toml:24`: stand-in.

6d. Callers construct `FsActionSummaryLister::new(fs)`:
- `tddy-coder/src/run.rs:1553` and `tddy-bsp/whole/tests/session_catalog_populate.rs:60` use
  `tddy_core::session_actions::FsActionSummaryLister`. It is reachable through `tddy-core/src/lib.rs:12`,
  `tddy-session-actions/src/lib.rs:12` and `tddy-session-actions/src/session_actions/mod.rs:8`.
- Once #1546 has landed, LK1's `SqliteSessionCatalogs` becomes `SqliteSessionCatalogs { actions: Arc<dyn
  ActionSummaryLister> }`, and `tddy-daemon/src/mount_entries.rs` passes
  `tddy_session_store::session_actions::FsActionSummaryLister`. Add `//packages/tddy-session-store` to tddy-daemon's
  deps, which a wiring node may hold.
- Before #1546, `tddy-bsp/src/service.rs:97` passes `tddy_core::session_actions::FsActionSummaryLister`.

6e. Move `tests/session_catalog_acceptance.rs` and `tests/session_catalog_red.rs` whole into a new part,
`packages/tddy-session-catalog/whole/wiring-tests`. They write YAML manifests, which only real discovery reads, and
they now pass `FsActionSummaryLister`.
- Register the part like `packages/tddy-subagent-worktree/whole/wiring-tests`: `BUILD.bazel` with `testonly`,
  `lib = False` and dev_deps; `Cargo.toml`; `README.md`; root `Cargo.toml` members; root `BUILD.bazel`
  workspace-cargo-files (near `:265`) and `FLAT_DEPENDENCY_PACKAGES` (near `:348`); and a `crates.json` row with
  class `wiring_tests_only`.
- `tests/fs_port.rs` stays.

### 7. Test-only rows T51 and T45

7a. `git mv` the twelve `packages/tddy-workflow-recipes/tests/pr_stack_*.rs` files and `tests/common/mod.rs` to
`packages/tddy-work-queue/tests/`, keeping their names. Work-queue has no `tests/common` today. In them:
- `tddy_core::changeset::{…}` becomes `tddy_changeset_api::api::changeset::{…}`, through
  `tddy-changeset/api/mod.rs:14-15` and `format/src/changeset.rs:9-10`.
- `tddy_core::changeset::write_changeset_on` becomes `tddy_changeset_api::api::store::write_changeset_on`, at
  `api/store.rs:48`.
- `tddy_core::WorkflowError` becomes `tddy_session_store_api::api::error::WorkflowError`, at `api/mod.rs:8` and
  `error.rs:22`. It is the type `tddy_github_api`'s traits use (`tddy-github/api/pr_api.rs:8`).

Remove `//packages/tddy-work-queue` from `tddy-workflow-recipes/BUILD.bazel:27` and `Cargo.toml:37`. Drop other
dev_deps only when grep shows no remaining user.

7b. Move `a_session_linked_to_an_item_is_addressed_by_its_queue` and its helper
(`tddy-tool-engine/tests/work_item_link_tools.rs:55-87`), unchanged, to
`packages/tddy-tool-engine/whole/wiring-tests/tests/work_item_link_access.rs`.
- Its `WorkItem`/`WorkQueue` import becomes `tddy_changeset_api::api::changeset`.
- The part already exists on master (#1487, class `wiring_tests_only`, `crates.json:772`). Add
  `//packages/tddy-work-queue` and `//packages/tddy-changeset/api:api` to its dev_deps (`BUILD.bazel`), and the matching
  Cargo.toml lines (`tddy-changeset` stands in for the api). Its existing `//packages/tddy-tool-engine` dev_dep stays.
- Remove `//packages/tddy-work-queue` from tool-engine's `BUILD.bazel:30` and `Cargo.toml:59`.

### 8. Cargo.lock

Hand-edit the dependency lists of the packages whose Cargo.toml lost a line, and add an entry for the one new part (6e). Then extend the
existing tool-engine wiring-tests entry.
Workspace crates only.

## Verification

- `scripts/bazel-run.sh test --disk_cache= //tools/flat-dependencies:all` must be green.
- Run the `-Dwarnings` build of every target of each changed package, and of the rdeps of the changed public surfaces:
  - `tddy-session-worktree`, its `api`, `tddy-subagent-worktree` and its `api`;
  - `tddy-presenter`, `tddy-coder`, `tddy-discovery`, `tddy-daemon-sandbox` and `tddy-agent-launch`;
  - `tddy-work-queue`, `tddy-workflow`, `tddy-git`, `tddy-session-files`, `tddy-session-store`,
    `tddy-session-catalog` and `tddy-bsp`;
  - `tddy-workflow-recipes`, `tddy-tool-engine`, the `whole/wiring-tests` parts of `tddy-session-catalog` (new), `tddy-tool-engine` and `tddy-subagent-worktree`, and `tddy-daemon-rpc`'s wiring
    tests.
- Run the touched packages' hermetic structure tests, `bash scripts/run-ci-script-checks.sh`, and
  `rustfmt --edition 2021 --check` on the changed `.rs` files.

## Decisions

- **P514 stays (restored byte-identical).** This is no product decision. The part of `tddy-session-store` that runs
  actions (`src/session_actions/`, about 1,350 lines) has one behavioural consumer, `tddy-session-actions`'s job runner
  (`runner.rs:14-22`, about 15 engine calls into `runtime`, manifest parsing and validation). Two ways to cut the row
  were weighed:
  - An engine port of about 18 methods, task handles included. It is too large and fragile for this node.
  - Merging that code into `tddy-session-actions`. That carries `runtime.rs`'s `tddy_actions::{ProcessRuntime,
    action_spec_from_session_manifest, …}` across and creates a new `tddy-session-actions`→`tddy-actions` edge, unless
    AC1 has first given `tddy-actions` an api and a port (P537).

  Proposal: cut P514 as a follow-up node after AC1, which moves the engine into `tddy-session-actions` onto
  `tddy-actions`' api.
- `count_divergence` moves to `tddy-git` instead of behind a session-worktree port. It is git plumbing, and the move
  adds no row: P392 and P341 already exist. Its acceptance test keeps a real clone.
- The presenter's stamping tests use a `git rev-parse` HeadReader double. The filesystem resolver is tested in
  `tddy-session-worktree`.
- The daemon-sandbox conversation test splits into a port-routing test, which stays, and a real-git test, which moves
  to subagent-worktree's wiring tests. The assertions are unchanged.
- `tddy-core` re-exports `tddy_changeset::api` explicitly: with `tddy-session-worktree` now re-exporting an `api`
  too, the two root globs were ambiguous under `-Dwarnings`. `tddy_core::api` means what it did.
