# flat-t4 n73: a session's agents behind an interface (#flat-t4 73)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-session-agents` gets an interface, `tddy-session-agents/api`: three ports for the agent roster, one for what a session's agent is doing, and the values a start seeds a roster with.
- It gets a library part, `tddy-session-agents/rules`: the rules over a session record, a roster record and a peer's refusal, which need no state and no port.
- `tddy-agent-launch` and `tddy-session-split` name those two only, their tests included. `tddy-session-lifecycle`, which builds both handles, fills the ports with the `AgentRoster` and the
  `SessionAgentInferenceStore` it already holds.
- No behaviour changes: the same calls in the same order, the same refusals and texts.

## Rows cut

| Row | From | To |
|---|---|---|
| P27 | `tddy-agent-launch` | `tddy-session-agents` |
| P332 | `tddy-session-split` | `tddy-session-agents` |

P304 (`tddy-session-lifecycle` → `tddy-session-agents`) stays, in n81.

## Every use, on `bb994a304`

**`packages/tddy-agent-launch/src`**

| Place | Uses | Becomes |
|---|---|---|
| `launch_ports.rs:49`, `:156` | `AgentRoster`, the field `agent_roster` | `Arc<dyn SessionAgentRosters>` |
| `launch_ports.rs:31`, `:190`; `svc_signal_delete_session.rs:563` | `HostedAgentClones::forget_checkout` | `agent_roster.forget_hosted_checkout`; the field `hosted_agent_clones` goes |
| `launch_ports.rs:32`, `:186`; `session_list_feed_ports.rs:40`; `session_coordinate_handlers.rs:381`, `:470`, `:519-533`; `svc_signal_delete_session.rs:567` | `SessionAgentInferenceStore`, `inferred_activity`, `session_agent_status`, `AgentActivity::to_proto` | `Arc<dyn AgentActivityInference>`: `listed_activity`, `forget` |
| `session_coordinate_handlers.rs:30`, `:258` | `resolve_exec_tool_worktree` | `agent_roster.exec_tool_worktree` |
| `cli_branch_starts.rs:200`, `:339`; `svc_start_sandboxed_cli_harness_session.rs:20`, `:213`; `opencode_cli_spawn.rs:217`; `opencode_cli_spawn/session_start.rs:56` | `DaemonSeedCloneClaimant`, `SeededAgentClones`, `SeedCodebase`, the guard's `keep` | the port `SeededAgentClones`, the value `SeedCodebase`, `Box<dyn ClaimedSeedClones>` |
| `workspace_branch_start.rs:3`, `:67-68`, `:121-126`, `:135-139`; `svc_start_session_core.rs:367-420` | `SeedCodebase::read`, then seed, then unwind, with the codebase and the agents carried apart | `seed_session_agent_roster(session_dir)` answers a `SeededRoster`, which the unwind takes |
| `cli_branch_starts.rs:197`; `workspace_branch_start.rs:42`, `:200`; `svc_start_session_core.rs:153`; `svc_start_sandboxed_cli_harness_session.rs:127`, `:131`; `svc_resume_session.rs:243`; `svc_resume_sandboxed_cli_harness_session.rs:206`; `svc_signal_delete_session.rs:455`, `:605` | methods of `AgentRoster` | the same names on the port |
| `cli_harness_jail.rs:23`, `jail_session_files.rs:8`, `relaunch_jail_dirs.rs:3` | `roster_replacement_pairs` | the module moves here |
| `jail_session_files.rs:4`, `opencode_cli_spawn.rs:517`, `svc_resume_sandboxed_cli_harness_session.rs:16` | `started_roster_rev`, `roster_agent_ids` | `rules` |
| `workspace_branch_start.rs:4` | `workspace_roster_admits` | `rules` |
| `svc_index_workspace_worktree.rs:29` | `resolve_worktree_root_for_session` | `rules::recorded_worktree_root` over `read_session_metadata_on` |
| `launch_ports.rs:15`, `jail_env_builders.rs:8` | doc links | the interface |

**`packages/tddy-session-split`**

| Place | Uses | Becomes |
|---|---|---|
| `src/split_ports.rs:44`, `:151`; `split_claude_cli_start.rs:64`; `svc_start_sandboxed_codebase_session.rs:45` | `AgentRoster::resolve_specialized_agent_defs` | `Arc<dyn SessionAgentDefs>` |
| `src/split_codebase_branch.rs:81` | `agent_roster.user_resolver` | a field `user_resolver: SessionUserResolver` of `SplitSessions` |
| `src/split_ports.rs:59`, `:208-234` | `AgentHostCallbacks`, for `worktree_snapshot` alone | `SplitHost: RemoteSnapshotSource` (`tddy-daemon-extensions`); the adapter `HostWorktreeSnapshots` goes |
| `src/split_claude_cli_start.rs:93`, `svc_start_sandboxed_codebase_session.rs:69` | `workspace_start_request` | the function moves here |
| `src/svc_paired_codebase_teardown.rs:11`, `:87`, `:123`; `svc_resume_split_wiring.rs:36` | `peer_has_no_such_session`, `split_pairing` | `rules` |
| `src/workspace_session.rs:445`, `:462` | `resolve_worktree_root_for_session`, and a re-export of it | `rules::recorded_worktree_root`; the re-export goes |
| `tests/split_room_hosting_port.rs:47-52`, `:361`, `:604-645`, `:1020-1060` | a real `AgentRoster` over real stores, and a double of `AgentHostCallbacks` | a double of `SessionAgentDefs`, and one method of `RemoteSnapshotSource` |

No test under `tddy-agent-launch/{tests, whole}` names the crate.

## Boundaries

- One new library part and one new interface. No external crate new to the workspace, no allowlist row added, no stub.
- Edges lost: P27, P332. Edges gained: both crates to the interface and the library part; `tddy-session-split` to `tddy-changeset/api`; `tddy-session-lifecycle` to both.
- `tddy-session-split` loses its test edge to `tddy-room-client`: `NoRoomTransport` was for the real roster only.
- No re-export is added, but for `pub use tddy_session_agents_api::api`, which the guide asks of every implementation.
- Not touched: the RPC surface, `service.rs`, `session_agent_clone.rs`, the clone mirror, `AgentHostCallbacks` (the agent topic keeps it, `worktree_snapshot` included).

**Size** (`lines.py`, production lines): `tddy-session-agents` 7,235, about 200 less; `tddy-session-split` 4,337, about 50 more; `tddy-agent-launch` 37,103, over the limit already, about the same.

## Placement

**Streak:** `#flat-t4`, node 73
**Unit:** standalone, one PR
**Base:** `master` at `bb994a304`
**Branch:** `feature/flat-t4/session-agents-api`

## Dependencies

Both needs have landed: n60 (#1604, `e3ee54532`) and n67 (#1670, `49356e88e`). Nothing else is needed.

**Open PRs that share files:**

| PR | Shared files | How |
|---|---|---|
| **#1732** (n85a) | `tddy-agent-launch/{BUILD.bazel, src/launch_ports.rs}`; `tddy-session-lifecycle/{BUILD.bazel, Cargo.toml, src/connection_service.rs, connection_service/handler_state.rs}`; `crates.json`; root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock` | It adds the field `session_tools`, we change two fields and remove one. Both edit the literals in `handler_state.rs:377-440`. Line conflicts only |
| **#1740** (n75b) | `tddy-agent-launch/{BUILD.bazel, src/launch_ports.rs, src/session_coordinate_handlers.rs, src/session_list_feed_ports.rs, src/svc_resume_session.rs, src/opencode_cli_spawn/session_start.rs}`; `handler_state.rs`; `crates.json`; root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock` | It adds the field `key_settler`, and edits other functions of those files. Line conflicts only |
| #1738 (n85b) | as #1732 | as #1732 |
| #1739 (n24e) | the `tddy-agent-launch` files of #1740 | imports |
| #1733 (n24d) | `tddy-session-lifecycle/{BUILD.bazel, src/connection_service.rs, connection_service/handler_state.rs}`; `Cargo.lock` | imports and a dependency line |
| #1728 (n45b) | `tddy-session-lifecycle/{BUILD.bazel, Cargo.toml}`; `crates.json`; root `BUILD.bazel`, `Cargo.toml`, `Cargo.lock` | rows and dependency lines |

None of them names a type that this PR moves. Build it after #1732, which is next; #1740 and this one go in either order, and the second rebases.

**Waits for this:** n78 (P29, P14) and n81 (P304).

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P27.json` and `P332.json` are deleted.
- [x] `//tools/flat-dependencies:all`: `guard_test` fails on exactly these two edges.
- No stubs are pushed.

## Plan

### 1. `tddy-session-agents/rules`, a library

Crate `tddy_session_agents_rules`. Depends on `tddy-changeset/format` and `tddy-rpc` only.

```rust
// pairing.rs, from peer_session_answer.rs
pub fn split_pairing(meta: &SessionMetadata) -> Option<(&str, &str)>;

// peer_refusal.rs, from peer_session_answer.rs
pub const SESSION_NOT_HELD_HERE: &str;
pub fn peer_has_no_such_session(status: &Status) -> bool;
pub fn peer_does_not_hold_the_session(status: &Status) -> bool;

// worktree_root.rs: the body of resolve_worktree_root_in_session_dir, without the read
pub fn recorded_worktree_root<E>(read: Result<SessionMetadata, E>) -> Result<PathBuf, Status>;

// roster_records.rs, from agent_records.rs and agent_roster.rs
pub fn started_agent_id(reference: &str, local_instance_id: &str) -> Result<AgentId, Status>;
pub fn started_roster_rev(agents: &[SessionAgentRecord]) -> u64;
pub fn roster_agent_ids(agents: &[SessionAgentRecord]) -> Vec<String>;

// workspace_roster.rs, the whole module
pub fn workspace_roster_admits(record: &SessionAgentRecord, local_daemon_instance_id: &str) -> Result<(), Status>;
```

- `recorded_worktree_root` exists because `read_session_metadata_on` is in `tddy-changeset/api`, which a library may not name. Its caller reads, it keeps both refusals in one place:
  `recorded_worktree_root(read_session_metadata_on(fs, &session_dir))`.
- `resolve_worktree_root_for_session` and `resolve_worktree_root_in_session_dir` stay in `tddy-session-agents` for its own code and the session host, over the same rule.

### 2. `tddy-session-agents/api`

`has_api = True`. Depends on `tddy-changeset/api`, `tddy-daemon-kernel/api`, `tddy-discovery/api`, `tddy-rpc`, `tddy-service-interface`, `tddy-session-activity/rules`. Macro crate: `async-trait`.

```rust
// seed.rs
pub struct ClaimedAgentClone { pub codebase_session_id: String, pub commissioned: bool }

#[derive(Clone)]
pub struct SeedCodebase {
    pub session_dir: PathBuf,
    pub worktree_root: Option<PathBuf>,
    pub project_id: String,
    pub enforces_withdrawal: bool,
}
impl SeedCodebase {
    pub fn of_a_starting_session(
        session_dir: PathBuf, worktree_root: PathBuf, project_id: &str, enforces_withdrawal: bool,
    ) -> Self;
}

pub struct SeededAgent {
    pub agent_id: String,
    pub daemon_instance_id: String,
    pub clone: Option<ClaimedAgentClone>,
}

/// A roster a start has put on a session, as its unwind needs it.
pub struct SeededRoster { pub codebase: SeedCodebase, pub agents: Vec<SeededAgent> }

/// The clones a start has claimed. Dropped without `keep`, they are given back to their peers.
#[must_use]
pub trait ClaimedSeedClones: Send + Sync {
    fn keep(self: Box<Self>);
}

// rosters.rs
#[async_trait]
pub trait SessionAgentDefs: Send + Sync {
    async fn resolve_specialized_agent_defs(
        &self, specialized_agents: &[String],
    ) -> Result<Vec<SpecializedAgentDef>, Status>;
}

#[async_trait]
pub trait SeededAgentClones: Send + Sync {
    async fn claim_for_seed(
        &self, session_id: &str, codebase: &SeedCodebase, session_token: &str,
        records: &mut [SessionAgentRecord],
    ) -> Result<Box<dyn ClaimedSeedClones>, Status>;
}

#[async_trait]
pub trait SessionAgentRosters: SessionAgentDefs + SeededAgentClones {
    async fn agent_def_for_spawn(
        &self, agent: &str, caller: &str,
    ) -> Result<Option<SpecializedAgentDef>, Status>;
    async fn seeded_roster_records_placed(
        &self, specialized_agents: &[String], clone_placed_agents: &[String],
    ) -> Result<Vec<SessionAgentRecord>, Status>;
    async fn seed_session_agent_roster(
        &self, session_id: &str, session_dir: &Path, session_token: &str,
        records: Vec<SessionAgentRecord>,
    ) -> Result<SeededRoster, Status>;
    async fn unwind_seeded_roster(&self, session_id: &str, session_token: &str, seeded: SeededRoster);
    async fn start_hosted_agent_clone(
        &self, placement: &AgentClonePlacement, sessions_base: &Path, codebase_session_id: &str,
        project_id: &str, session_token: &str,
    ) -> Result<(), Status>;
    async fn tear_down_every_agent_clone(
        &self, session_id: &str, session_token: &str,
    ) -> Result<(), Status>;
    async fn refuse_an_unreachable_clone_host(&self, session_id: &str) -> Result<(), Status>;
    fn forget_hosted_checkout(&self, codebase_session_id: &str);
    /// The sessions base and the worktree an exec tool of an authenticated caller runs in.
    fn exec_tool_worktree(&self, req: &ExecuteToolRequest) -> Result<(PathBuf, PathBuf), Status>;
}

// activity.rs
pub struct ListedActivity {
    pub status: SessionAgentStatus,
    pub last_activity: Option<SessionAgentActivity>,
}

pub trait AgentActivityInference: Send + Sync {
    /// Follow the session's conversation from now on, and say what its agent is doing.
    fn listed_activity(
        self: Arc<Self>, feed: &dyn AgentActivity, session_id: &str, session_dir: &Path,
        hook_status: Option<SessionActivityStatus>,
    ) -> ListedActivity;
    fn forget(&self, session_id: &str);
}
```

`AgentActivity` in `listed_activity` is the kernel's port (`tddy_daemon_kernel_api::api::agent_activity`), not the value of the same name in `session_agent_status.rs`.

### 3. `tddy-session-agents`

- `agent_host_callbacks.rs`: `AgentRoster` implements the three roster ports. Each method calls the inherent one of the same name, which stay as they are for the session host. Two do more:
  - `seed_session_agent_roster` reads the `SeedCodebase` from `session_dir` first, as `workspace_branch_start.rs:121` does today, then seeds;
  - `exec_tool_worktree` calls `resolve_exec_tool_worktree` with the roster's own fields.
- `DaemonSeedCloneClaimant` goes: its `claim_for_seed` is the roster's.
- `seeded_clone_guard.rs`: `SeededCloneGuard` implements `ClaimedSeedClones`. Its `Drop` does not change. `nothing_claimed` has no caller and goes.
- `seed_codebase.rs`: `SeedCodebase::read` and `of_session_metadata` become the free functions `read_seed_codebase` and `seed_codebase_of`, as the type is now the interface's.
- `session_agent_inference.rs`: the store implements `AgentActivityInference` with `ensure_tailing`, `latest`, `inferred_activity`, `session_agent_status` and `to_proto`, in today's order.
  These stay public: the wiring test reads them.

### 4. What moves

All by hand (operator, 2027-01-02):

| What | From | To | Tests |
|---|---|---|---|
| `split_pairing`, the two `peer_*` predicates, `SESSION_NOT_HELD_HERE` | `tddy-session-agents/src/peer_session_answer.rs` | `rules` | 1 unit test |
| `started_agent_id`, `started_roster_rev`, `roster_agent_ids` | `agent_records.rs`, `agent_roster.rs` | `rules` | |
| `workspace_roster.rs`, with `tests/workspace_roster_admission.rs` | `tddy-session-agents` | `rules` | 3 |
| `ClaimedAgentClone`, `SeedCodebase`, `SeededAgent`, `SeededAgentClones` | `seed_codebase.rs`, `seeded_clone_guard.rs` | `api` | |
| `roster_replacement.rs`, whole | `tddy-session-agents/src` | `tddy-agent-launch/src`, its one production user | |
| `workspace_start_request` | `tddy-session-agents/src/agent_roster.rs` | `tddy-session-split/src/workspace_start_request.rs`, its one production user | |
| `workspace_start_request_unit_tests.rs`, whole | `tddy-session-lifecycle/src/connection_service/` | beside it, in `tddy-session-split/src` | 13 |

17 tests move and keep their names. None is dropped.

### 5. The callers that are not cut

- `tddy-session-lifecycle`:
  - `handler_state.rs:293-440`: `agent_roster: Arc::new(self.agent_roster())` in both handles, `user_resolver` in `split_sessions()`, and no `hosted_agent_clones` in `launch_sessions()`.
  - `svc_agent_host_ports.rs`: nothing to add. The host implements `RemoteSnapshotSource` already.
  - `connection_service.rs`: `roster_replacement` leaves `:178`, `pub use roster_replacement::*` (`:226`) and the test module (`:346`) go.
  - `svc_close_session.rs:232`, `close_plan.rs:161`, `:368`, `close_task/codebase.rs:7`: the rules, from `rules`.
  - `svc_session_agent_port_adapters.rs:68`, `:109`: `seed_codebase_of`, and `ClaimedAgentClone` from the interface.
- `tddy-daemon/src/runtime/mount/workspace_roots.rs:27`: `tddy_session_lifecycle::connection_service::peer_session_answer::resolve_worktree_root_for_session`, which is there today.
- `tddy-daemon-rpc/whole/coding-agent-tests/tests/session_agent_replacement_acceptance.rs:31`: `roster_replacement_pairs` from `tddy_agent_launch`, which the part depends on already.

### 6. Manifests

- New: `packages/tddy-session-agents/api/BUILD.bazel`; `packages/tddy-session-agents/rules/{BUILD.bazel, Cargo.toml, README.md}`, with `members`, the two lists of the root `BUILD.bazel`
  (packages and `-cargo-files`), the row `tddy-session-agents/rules` (`library`) in `crates.json`, and `Cargo.lock` with `//:crates_repin`.
- `tddy-agent-launch` and `tddy-session-split` keep `tddy-session-agents` in `Cargo.toml`, as the interface has no Cargo package of its own, and gain `tddy-session-agents-rules`.
- `bazel/acceptance/{flat-api-github-api, flat-deps-fs-session-activity, flat-deps-git-program-callers, session-crates}.txt`: `test-workspace_roster_admission` is now in `rules`.
- `docs/ft/daemon/remote-codebase-mode.md:314` names `tddy_session_agents::workspace_roster`; fix it at the wrap, with the two module tables in `tddy-session-agents/docs`.

### 7. Tests

- New, in `tddy-session-agents/whole/wiring-tests/tests/agent_session_status_inference_unit.rs`: a listing through `AgentActivityInference` reports the status and the last activity the parts give,
  and after `forget` it starts from nothing observed.
- New, unit, in `tddy-session-agents`: claimed clones that are dropped are given back, and kept ones are not, both through `Box<dyn ClaimedSeedClones>`. Nothing tests the guard by itself today.
- New, in `rules`: the two refusals of `recorded_worktree_root`, and the root it reads.
- In `split_room_hosting_port.rs`, the double answers an empty request with no definitions, as the real roster does before it reads anything, and fails the test on any other.
- Run: every test of `tddy-session-agents`, its `rules`, `api` and `whole`, `tddy-session-split`, `tddy-agent-launch`, `tddy-session-lifecycle`; the one suite of `tddy-daemon-rpc`;
  `//tools/flat-dependencies:all`. Then `scripts/run-ci-script-checks.sh`.

## Where a seam could change behaviour

| Seam | Why it does not |
|---|---|
| `GetWorktreeSnapshot` resolved its user's directories with `OsUserDirs`, and now with the roster's `user_dirs` | The host fills that field from `user_dirs()`, which is `OsUserDirs` (`handler_state.rs:78`) |
| `forget_checkout` was called on the launch handle's own `Arc` | The roster holds the same one (`handler_state.rs:304`, `:405`) |
| The guard of the claimed clones is behind a `Box` | Dropping the box runs the same `Drop`, at the end of the same scope |

## Decisions

Taken by the planning agent, 2027-01-02.

1. **One PR, not two.** The rows share the library part, the interface and the same lines of `handler_state.rs`. Split by row, the second PR would edit all of them again. It is about 50 files, most of them
   one or two lines.
2. **Three roster ports, not one.** `tddy-session-split` needs a single method, and its test double then has one. Alternative: one trait of eleven methods, with a double that refuses ten.
3. **A library part for the rules, not methods on the port.** They read one record and keep nothing, and some callers are free functions with no handle. `workspace_roster_admits` is a rule of the domain;
   `tddy-session-activity/rules` and `tddy-worktree-service/rules` hold such rules with the same class.
4. **`roster_replacement_pairs` and `workspace_start_request` move to their one production user.** They name `tddy-discovery/api` and `tddy-service-interface`, which a library may not.
5. **`listed_activity` joins five steps in one method.** The listing is their only caller, and the vocabulary of `session_agent_status.rs` then stays inside. Alternative: a port with `ensure_tailing` and
   `latest`, and `AgentActivity` in the interface.
6. **`SplitHost` extends `RemoteSnapshotSource`, not `AgentHostCallbacks`.** The split topic calls one of its six methods, and that port has the same one.
7. **Self-review of the contract against this changeset:** the two deleted rows are the two the plan cuts. Every use in both crates is in the tables above, from a search for `tddy_session_agents` and for
   each field that holds one of its types. No row is its own cascade, so none is left out.

## Green wave

After #1732. Can be built beside #1738 and #1739 with line conflicts only. No engine run.
