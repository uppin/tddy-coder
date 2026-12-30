# flat-t4 n49: conversation worktrees and session mirrors behind apis (#flat-t4 49)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch`, `tddy-session-agents` and `tddy-session-lifecycle` stop depending on
  `tddy-subagent-worktree`. They name its api and hold a conversation's worktree as a port.
- `tddy-session-agents` stops depending on `tddy-session-sync`. It names a new api and holds the mirror of
  a hosted clone as a port.
- `tddy-daemon` builds both implementations and installs them on the session host.
- No behaviour changes in the daemon.

## Rows cut

| Row | From | To |
|---|---|---|
| P32 | `tddy-agent-launch` | `tddy-subagent-worktree` |
| P269 | `tddy-session-agents` | `tddy-session-sync` |
| P270 | `tddy-session-agents` | `tddy-subagent-worktree` |
| P310 | `tddy-session-lifecycle` | `tddy-subagent-worktree` |

No row of the node is left out. After it, no allowlist row points to either target.

## Boundaries

- New edges: the three callers -> `tddy-subagent-worktree/api`; `tddy-session-agents`,
  `tddy-session-lifecycle` -> `tddy-session-sync/api`; `tddy-daemon` (wiring) -> both implementations.
- `tddy-subagent-worktree/api` gains `tddy-fs/contract` and `tddy-git-exec/contract`. The new
  `tddy-session-sync/api` depends on those two and on `tddy-service-interface`. No external crate is new to
  the workspace.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- `tddy-spawn`, `tddy-supervisor` and `tddy-remote-shell` are not touched, nor is how a close or a clone runs
  as another OS user.
- `ConversationCalls`, the port of a jail's relayed calls, keeps its methods.
- Size (`lines.py`, production / tests): `tddy-agent-launch` 36,019 / 20,987, `tddy-session-lifecycle`
  19,871 / 48,672, `tddy-daemon-rpc` 25,592 / 46,769, `tddy-daemon` 6,866 / 17,943, `tddy-session-agents`
  7,491 / 3,092, `tddy-subagent-worktree` 1,604 / 2,145, `tddy-session-sync` 1,565 / 1,296. The first four are
  over the limit and get type, path and parameter changes only. Treatment: none.

## Prerequisites

- [Split order of the packages over 10,000 lines](../todo/2026-12-25-flat-dependencies-split-order.md):
  during. No split here.
- [session_agent_clone.rs is two daemons in one module](../todo/2026-09-12-session-agent-clone-is-two-daemons-in-one-module.md)
  and its [size record](../../../packages/tddy-session-agents/docs/code-issues/oversized-file-session-agent-clone.md):
  not absorbed. The file changes at the mirror's call sites only.
- [exec_tool/ports.rs](../../../packages/tddy-daemon-rpc/docs/code-issues/oversized-file-exec-tool-ports.md),
  [close_task.rs](../../../packages/tddy-session-lifecycle/docs/code-issues/oversized-file-close-task.md),
  [launch_jailed](../../../packages/tddy-agent-launch/docs/code-issues/complexity-jail-launch-launch-jailed.md):
  a few lines each, re-measured at wrap. Not absorbed.

## Placement

**Streak:** `#flat-t4`, node 49
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/conversation-worktrees`
**Why standalone:** the node map gives it no needs.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1612 (n63, ready) | `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch` and `tddy-session-lifecycle` |
| #1610 (n32, draft; planned edits) | the same manifests; `launch_ports.rs`, `jail_launch.rs`, `tab_jail_launch.rs`, `local_exec_tools.rs` and its user-shell tests, `handler_state.rs`, `svc_close_session`, `mount_host.rs`, `tests/close_session.rs`, `in_jail_conversation_acceptance.rs` |
| #1611 (n39, draft; planned edits) | `exec_tool/ports.rs` at the same call (its git comes from the host), `handler_state.rs`, `tddy-daemon-rpc/BUILD.bazel` |
| #1615 (n40, draft; planned edits) | `launch_ports.rs`, `svc_host_groups.rs`, `handler_state.rs`, `mount_host.rs`, the same manifests, `bazel/acceptance/` |
| #1616 (n38, draft; planned edits) | `BUILD.bazel` and `Cargo.toml` of `tddy-daemon-rpc/whole/wiring-tests` and `tddy-session-lifecycle`, `bazel/acceptance/`. It moves other suites into the same part; none is in both lists |

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P32.json`, `P269.json`, `P270.json` and `P310.json`, so `guard_test`
fails on exactly those four edges until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1. Best after #1612, which is ready, and after #1610 and #1611 if they are close: they edit the same calls.
**Greenable independently:** yes.
**Blocks:** no node.

## Plan

### 1. Values to `tddy-subagent-worktree/api`

They move as they are, with their derives, `Display`, `Error` and unit tests. The crate's own modules import them
from the api; `lib.rs` does not re-export them.

| Api module | Items |
|---|---|
| `conversation_id` | `CONVERSATION_ID_MAX_LEN: usize`; `ConversationId` with `parse(raw: &str) -> Result<Self, UnsafeConversationId>` and `as_str(&self) -> &str`; `UnsafeConversationId(pub String)` |
| `tool_effect` | `ToolEffect { ReadOnly, Mutating }` with `of(tool_name: &str) -> Self` |
| `pull` | `PullOutcome { files, lines, conflicts }`, `PullRange { from: Option<String>, to: Option<String> }`, `RangePullOutcome { commits, skipped, files, lines, conflicts }` |
| `diff` | `ConversationDiff { from, to, files, lines, diff, truncated, includes_caller_changes }` with its serde names |
| `worktree_error` | `WorktreeError { Git { args: Vec<String>, stderr: String }, Io { context: String, source: std::io::Error }, NotARepository(PathBuf) }` |

`DIFF_TEXT_CAP_BYTES` stays: only the implementation and its tests use it.

### 2. Ports: `tddy-subagent-worktree/api/conversation_worktrees.rs`

`BoxFuture` is the one in `conversation_call`.

```rust
/// One conversation's worktree, on the branch that holds its commits.
pub trait ConversationCheckout: Send + Sync {
    fn root(&self) -> &Path;
    fn branch(&self) -> &str;
    fn base(&self) -> &str;
    fn commit_changes<'a>(&'a self, subject: &'a str) -> BoxFuture<'a, Result<WorktreeChange, WorktreeError>>;
    fn pull_into_caller(&self) -> BoxFuture<'_, Result<PullOutcome, WorktreeError>>;
    fn pull_range<'a>(
        &'a self,
        range: &'a PullRange,
        already_pulled: &'a BTreeSet<String>,
    ) -> BoxFuture<'a, Result<RangePullOutcome, WorktreeError>>;
    fn reset_to<'a>(&'a self, target: &'a ResetTarget) -> BoxFuture<'a, Result<WorktreeReset, WorktreeError>>;
    fn diff<'a>(
        &'a self,
        from: Option<&'a str>,
        to: Option<&'a str>,
    ) -> BoxFuture<'a, Result<ConversationDiff, WorktreeError>>;
    fn sync_with_caller(&self) -> BoxFuture<'_, Result<SyncOutcome, WorktreeError>>;
    /// Remove the worktree, its branch and its base ref.
    fn remove(&self) -> BoxFuture<'_, Result<(), WorktreeError>>;
}

/// The conversation worktrees of one session worktree.
pub trait SessionConversations: Send + Sync {
    fn existing<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> BoxFuture<'a, Result<Option<Arc<dyn ConversationCheckout>>, WorktreeError>>;
    fn ensure<'a>(
        &'a self,
        conversation: &'a ConversationId,
    ) -> BoxFuture<'a, Result<Arc<dyn ConversationCheckout>, WorktreeError>>;
    /// Choose where one tool call of `conversation` runs, creating its worktree for a mutating one.
    fn open_call<'a>(
        &'a self,
        conversation: &'a ConversationId,
        tool_name: &'a str,
    ) -> BoxFuture<'a, Result<Box<dyn ConversationCall>, WorktreeError>>;
}

/// One tool call: run it at `root`, then `finish` it.
pub trait ConversationCall: Send + Sync {
    fn root(&self) -> &Path;
    /// Commit what a mutating call changed; the result as the caller should see it.
    fn finish<'a>(self: Box<Self>, result_json: &'a str) -> BoxFuture<'a, String>;
}

/// Makes the two ports for a session worktree, over the caller's git and filesystem.
pub trait ConversationWorktreeSource: Send + Sync {
    fn of_session(
        &self,
        git: GitProgram,
        fs: Arc<dyn Fs>,
        session_worktree: &Path,
        session_id: &str,
    ) -> Box<dyn SessionConversations>;
    fn calls(&self, git: GitProgram, fs: Arc<dyn Fs>) -> Arc<dyn ConversationCalls>;
}
```

### 3. The implementation: `tddy-subagent-worktree`

- `ConversationWorktree` implements `ConversationCheckout`, `ConversationWorktrees` implements
  `SessionConversations`. Both delegate to the inherent methods, which keep their signatures; the port's
  `remove(&self)` clones the handle, as `close_task.rs` does today.
- `open_call` runs `call_root` and keeps the worktree it returns. `finish` commits through that same handle with the
  tool's name as the subject, then merges with today's `ConversationRun::merge` code.
- `pub struct GitConversationWorktrees;` implements `ConversationWorktreeSource`: `ConversationWorktrees::new` and
  `GitConversationCalls::new`.
- `run_in_conversation` has no caller left and is removed. `ConversationRun` becomes private and loses `output`.

### 4. `tddy-session-sync/api` (new)

`BUILD.bazel` (`tddy_rust_api`), `lib.rs`, `mod.rs`; `has_api = True` on the parent; a line in the root `BUILD.bazel`.

Values that move as they are: `MirrorMarker`, `MARKER_FILENAME`, `MirrorError { NotOwned, ForeignSession, Git, Io }`,
`Delta { seq, prev_seq, base_commit, patch, scoped_paths }`, `ApplyOutcome`, `ReconcileReason`, `RecordDecision`,
`IgnoreReason`, `DeltaError`; the constants `LOCAL_WIP_REF`, `STREAM_DELTA_METHOD` and
`MIRROR_DELTA_SCOPE: DeltaScope`; and `wip_ref(session_id: &str) -> String`, the name of a ref on the wire.

```rust
/// A checkout this daemon keeps equal to a session's.
pub trait SessionMirror: Send + Sync {
    fn marker(&self) -> &MirrorMarker;
    /// What to do about `record`, given the last sequence applied here.
    fn decide(&self, record: &AgentActivityRecord) -> RecordDecision;
    /// The delta its stream's `chunks` carry.
    fn reassemble(&self, chunks: &[AgentActivityDeltaChunk]) -> Result<Delta, DeltaError>;
    fn apply(&mut self, fs: &dyn Fs, delta: &Delta) -> Result<ApplyOutcome, MirrorError>;
    fn record_restored(&mut self, fs: &dyn Fs, applied_seq: u64) -> Result<(), MirrorError>;
}

/// Opens the mirror at a directory, or claims the directory as one.
pub trait SessionMirrors: Send + Sync {
    fn open_or_create(
        &self,
        fs: &dyn Fs,
        git: GitProgram,
        dest: &Path,
        marker: MirrorMarker,
    ) -> Result<Box<dyn SessionMirror>, MirrorError>;
}
```

- `Mirror` implements `SessionMirror`; `decide` calls `decide_record(record, self.marker().last_seq)` and
  `reassemble` the free function. `pub struct GitSessionMirrors;` implements `SessionMirrors`.
- `tddy-session-sync-cli` and `session_sync_livekit_acceptance` keep using the implementation. They are wiring.

### 5. Injection

- `HostInstalls` (`svc_host_groups.rs`) gains `conversation_worktrees: Option<Arc<dyn ConversationWorktreeSource>>`
  and `session_mirrors: Option<Arc<dyn SessionMirrors>>`, both `None` until installed.
- `svc_git_port_builders.rs`: `with_conversation_worktrees(self, Arc<dyn ConversationWorktreeSource>) -> Self` and
  `with_session_mirrors(self, Arc<dyn SessionMirrors>) -> Self`, in the shape of `with_worktree_cut`.
- `handler_state.rs` passes them to `AgentRoster` (both), `LaunchSessions` and `LocalExecTools` (the first). The last
  gets it from a builder method, since `LocalExecTools::new` has seven parameters.
- `tddy-daemon/src/runtime/mount_host.rs`, `build_session_host`: installs `GitConversationWorktrees` and
  `GitSessionMirrors`. `tddy-daemon` gains the two dependencies.
- A host without them says so, where the port is first needed: `failed_precondition` for a conversation open, a jail
  launch, a `ConversationWorktree` operation and a hosted clone; the existing `refused(..)` answer for a tool call; and
  the existing "cannot be listed" entry, which blocks the close, when a session has a conversations directory. A
  `Shared` agent and a session without conversations never need the port.

### 6. Callers

| Crate | File | Change |
|---|---|---|
| `tddy-agent-launch` | `conversation_worktree_op.rs` | `run_conversation_worktree_op(conversations: &dyn SessionConversations, conversation_id: &str, op: Op)`; its helpers take `Option<Arc<dyn ConversationCheckout>>`; values from the api |
| | `jail_launch.rs`, `tab_jail_launch.rs` | `source.calls(self.git_program()?, self.fs.clone())` in place of `GitConversationCalls::new` |
| | `launch_ports.rs` | `LaunchSessions` holds the source |
| `tddy-session-agents` | `clone_placement.rs` | `open_conversation_worktree` and `open_session_clone` take `&dyn SessionConversations` or the source and answer `Arc<dyn ConversationCheckout>`; `ConversationWorktreeSync` and `CodingAgentConversationTurns` hold it |
| | `coding_agent.rs`, `svc_start_hosted_agent_clone.rs` | pass the source; `ConversationId` from the api |
| | `peer_session_answer.rs`, `agent_roster.rs` | `ConversationId`, `ToolEffect` from the api |
| | `session_agent_clone.rs` | `CloneMirrorSpec` gains `mirrors: Arc<dyn SessionMirrors>`; `CloneMirror.mirror` is `Box<dyn SessionMirror>`; `decide_record` and `reassemble` become its methods; values from the api |
| | `hosted_clone_start.rs`, `agent_host_callbacks.rs`, `agent_roster_state.rs` | `AgentRoster` and `AgentRosterState` carry the ports; no new parameter |
| `tddy-session-lifecycle` | `local_exec_tools.rs` | `open_call`, `route_tool` at `call.root()`, `call.finish(&response.result_json)` |
| | `svc_conversation_worktree_wiring.rs` | builds the session's conversations from the source |
| | `svc_close_session/{close_plan,close_task,conversation_worktrees}.rs` | `Removal::Conversation(Arc<dyn ConversationCheckout>)`; `conversation_worktrees_in` takes the source |
| | `coding_agent_launcher/headless.rs` | `ConversationId` from the api |
| `tddy-daemon-rpc` | `exec_tool/ports.rs` | the new signature; the source comes from the `LocalExecTools` it holds |

- `BUILD.bazel` of the three callers: `//packages/tddy-subagent-worktree/api:api` and, for session-agents and the
  lifecycle, `//packages/tddy-session-sync/api:api`. `Cargo.toml` of the callers as other api consumers have it;
  `Cargo.lock`.
- `AgentRoster` literals: `handler_state.rs`, `clone_host_precheck_tests.rs`, `split_room_hosting_port.rs`
  (`tddy-session-split`). The last two pass `None`.

## Suites

### To `tddy-daemon-rpc/whole/wiring-tests` (exists; already has `tddy-subagent-worktree`)

| Suite | Tests |
|---|---|
| `clone_placement_acceptance` | 3 |
| `clone_placement_exec_call_acceptance` | 5 |
| `clone_placement_routing_acceptance` | 4 |
| `headless_failed_open_leaves_nothing_behind` | 1 |
| `conversation_worktree_diff_acceptance` | 2 |
| `conversation_worktree_exec_tool_acceptance` | 7 |
| `conversation_worktree_host_bridge_acceptance` | 3 |
| `conversation_worktree_range_pull_acceptance` | 2 |
| `conversation_worktree_reset_acceptance` | 2 |
| `conversation_worktree_sync_acceptance` | 5 |

34 tests. Each builds its daemon with `TestDaemon::from_host(test_host(..).with_conversation_worktrees(..))` and keeps
every assertion. None has a capability tag. The part gains `tddy-service/replay` and `futures-util`.

### Other moves

- `tddy-session-lifecycle/tests/close_session.rs`: `the_preview_lists_a_conversation_worktree_with_its_dirty_files`,
  `a_confirmed_close_removes_a_conversation_worktree_with_its_branch_and_base_ref` and their helper
  `a_conversation_worktree_of` go to `whole/tools-cli-tests/tests/close_session_conversations.rs`, tagged
  `host-tools` as the original is. The part gains `tddy-subagent-worktree`. The rest stays; the unreadable-directory
  test takes `SUBAGENT_WORKTREES_DIR` from the api.
- `tddy-session-agents/src/clone_placement/sync_notice_tests.rs` (7 tests over real git) goes to
  `whole/wiring-tests/tests/clone_placement_sync_notice.rs`. `open_conversation_worktree` and
  `CodingAgentConversationTurns` (with `new`) become `pub`. The part gains `tddy-subagent-worktree` and
  `tddy-workspace-bins`.

### Suites that stay and change

- `tddy-subagent-worktree/whole/wiring-tests`, `run_in_conversation_acceptance`: through `open_call`. What it read from
  `run.change` it reads from the finished JSON.
- `conversation_worktree_jail_route_unit_tests.rs` (lifecycle, 2 tests): a fake `ConversationWorktreeSource`.
- Suites that start a real jail install the source: `remote_codebase_clone_placement_acceptance`,
  `in_jail_conversation_acceptance` and the jailed suites beside them; in
  `tddy-session-lifecycle/whole/jail-tests`, every fixture that builds a `DaemonSessionHost`. That part gains
  `tddy-subagent-worktree`.
- `tddy-daemon/tests/session_agent_remote_acceptance.rs` builds two hosts itself: both install the mirrors and the
  source. Any other `tddy-daemon` suite that opens a clone or a jail does the same.

### Lists that name the moved suites

`bazel/acceptance/`: `daemon-rpc.txt`, `session-lifecycle.txt`, `flat-api-{actions-api,fs-entry-points,remote-shell-api,ssh-key-api}.txt`,
`flat-ports-{changeset-format,sandbox-values}.txt`. `flat-ports-discovery-vocabulary.txt` names `close_session`, which stays.

## Decisions

- **A call object, not `ConversationCalls`, for the host's tool route.** `ConversationCalls::finish` looks the worktree up
  again, so a worktree that vanished during the call would give another message, and each call one more git run.
  `open_call` keeps the handle, as `run_in_conversation` does. Rejected: a generic method taking the executor, which a
  trait object cannot have.
- **A source that takes git and the filesystem per call.** Each call site resolves git at the moment it does today, with
  the error it has today. Rejected: a port built once with a resolved git, which moves that failure to startup.
- **`ConversationId::parse` and `ToolEffect::of` go to the api.** Both are methods of a value over its own input, with no
  state or I/O, which the guide lists for an interface. Rejected: a library part for two small types.
- **`decide_record` and `reassemble` stay behind the mirror port.** They are the work of the module. Rejected: a library
  part of `tddy-session-sync`, one more crate for two functions with one outside caller.
- **`remove(&self)`.** The close task holds its plan by reference and clones the handle today. A consuming method on a
  trait object would need a clone in the port.
- **`Option` ports with an explicit error, no default implementation.** A silent no-op would run a clone's tools in the
  session worktree or close over unread work.
- **The sync-notice tests move, with two items made `pub`.** Rejected: a fake worktree in place, which would drop the
  assertions on the files git merged.
- **Contract self-review:** every use of both crates outside them, tests included, was listed by grep and has a place in
  steps 1 to 6 or in `## Suites`. No row cascades and no follow-up node is needed. Still to confirm in `/green`, by a
  test-target build: which jailed suites and which `tddy-daemon` suites reach a port; a host that lacks one fails with the
  error of step 5, not silently.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P32.json`, `P269.json`, `P270.json` and `P310.json`
- [ ] `/green`: implement `## Plan`; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
