# flat-t4 AV: the session roster off tddy-agent-backend and tddy-core (#flat-t4 60)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-backend/api` gains one port, `ConversationDrivers`: open a coding agent's conversation over a command, over a stream, or headless. The drivers stay in `tddy-agent-backend`, which implements it.
- `tddy-session-agents` opens conversations through that port and takes every value from the api or library that owns it. It stops depending on `tddy-agent-backend` and `tddy-core`.

## Rows cut

P257 `tddy-session-agents` -> `tddy-agent-backend`, P260 `tddy-session-agents` -> `tddy-core`.

## Boundaries

- Classes: `tddy-session-agents`, `tddy-agent-backend`, `tddy-changeset`, `tddy-session-store` and `tddy-session-lifecycle` are deep modules; `tddy-session-activity/rules` is a library. One new row in `crates.json`: `tddy-session-agents-whole-wiring-tests` (`wiring_tests_only`).
- New edges, none to an implementation from a deep module:
  - `tddy-session-agents` -> `tddy-agent-backend/api`, `tddy-changeset/api`, `tddy-session-store/api`, `tddy-session-activity/rules`
  - `tddy-session-agents/whole/wiring-tests` -> `tddy-session-agents`, `tddy-agent-backend`, and what the moved suite names already
- No new external crate, no allowlist row added, no re-export added to `tddy-core`.
- Size (`lines.py`, production / tests): `tddy-session-agents` 7,392 / 3,627, which loses one 318-line suite; `tddy-agent-backend` 6,857 / 5,527 and its api 946, about 60 lines each. Treatment: none.
- Out of scope: the other rows of `tddy-session-agents`; `tddy-session-lifecycle`'s own suites that start an `AcpDriver` or `HeadlessDriver` through `tddy-core` (P286, n80).

## Placement

**Streak:** `#flat-t4` — node 60
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/agent-run-values`
**Why standalone:** the one node it needs, #1583, has landed.

## Dependencies

No behaviour need on an open node. Shared files:

| Node | Overlap | Order |
|---|---|---|
| #1598 (n26, draft) | `tddy-session-agents`: manifests, `src/coding_agent.rs`, and the suite `headless_coding_agent_opens_as_a_headless_conversation`. Both nodes create `tddy-session-agents/whole/wiring-tests` | **this node lands first.** It moves the whole suite, so #1598 no longer splits it or shares its fake CLI through `#[path]` |
| #1600 (n35, draft) | `tddy-session-agents`: manifests and imports in about 23 source files and 6 suites | import lines beside changed ones; whoever lands second merges |
| #1593 (n28, draft) | `handler_state.rs`; root `BUILD.bazel`, `Cargo.toml`; `crates.json` | the same |
| #1592 (n27, open) | root `BUILD.bazel`, `Cargo.toml`; `crates.json` | the same |
| #1603 (n50, draft) | `tddy-agent-backend/api`: another module | the same |

Needed by: n69, n73, n74, n76, n80.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the two row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes
**Blocks:** n69, n73, n74, n76, n80

## Plan

### 1. `tddy-agent-backend/api`

New `api/conversation_drivers.rs`, declared in `api/mod.rs`:

```rust
/// What an ACP conversation is opened with, whichever way its agent is reached.
pub struct AcpOpening<'a> {
    pub session: OpenSession,
    pub permissions: Arc<dyn PermissionHandler>,
    pub hooks: &'a PreparedAcpHooks,
}

/// Which half of opening an ACP conversation failed.
#[derive(Debug)]
pub enum AcpOpenError {
    /// The agent could not be started, or reached over its stream.
    Agent(BackendError),
    /// The agent runs, but its session did not open.
    Session(BackendError),
}

#[async_trait::async_trait]
pub trait ConversationDrivers: Send + Sync {
    /// HeadlessDriver::new
    fn headless(&self, command: HeadlessCommand) -> Arc<dyn ConversationDriver>;
    /// AcpDriver::spawn, then open_acp_conversation
    async fn open_spawned(&self, command: AcpAgentCommand, opening: AcpOpening<'_>) -> Result<Arc<dyn ConversationDriver>, AcpOpenError>;
    /// AcpDriver::spawn_over, then open_acp_conversation
    async fn open_relayed(&self, stream: UnixStream, opening: AcpOpening<'_>) -> Result<Arc<dyn ConversationDriver>, AcpOpenError>;
}
```

The other values the node map lists are in the api since #1583: `UsageTapSpec`, `OpenSession`, `McpServerSpec`, `HeadlessCommand`.

### 2. `tddy-agent-backend`

New `src/backend/conversation_drivers.rs`, a `pub mod` of `backend`: the adapter `LocalConversationDrivers { fs: Arc<dyn Fs> }` with `new(fs: Arc<dyn Fs>) -> Self`. Each method makes the calls named above it and nothing else. These keep their signatures for their other callers:

- `AcpDriver::spawn(fs: Arc<dyn Fs>, command: AcpAgentCommand, permissions: Arc<dyn PermissionHandler>, hooks: Arc<dyn AcpAgentHooks>) -> Result<Self, BackendError>`
- `AcpDriver::spawn_over(fs: Arc<dyn Fs>, stream: UnixStream, permissions: Arc<dyn PermissionHandler>, hooks: Arc<dyn AcpAgentHooks>) -> Result<Self, BackendError>`
- `open_acp_conversation(driver: AcpDriver, open: OpenSession, hooks: &PreparedAcpHooks) -> Result<AcpConversation, BackendError>`
- `HeadlessDriver::new(fs: Arc<dyn Fs>, command: HeadlessCommand) -> Self`

### 3. `tddy-session-agents`: opening a conversation (P257)

- `agent_host_callbacks.rs`: new `CodingAgentStarter { launcher: Arc<dyn CodingAgentLauncher>, drivers: Arc<dyn ConversationDrivers> }`, `Clone`. The field `AgentRoster::coding_agent_launcher` becomes `Option<CodingAgentStarter>`; `None` is still refused as "no coding-agent launcher configured".
- `coding_agent.rs`:
  - `start_coding_agent_session(starter: &CodingAgentStarter, launch: &CodingAgentLaunch, coding_agents: &CodingAgentRegistry)` replaces its `fs` and `launcher` parameters; `start_headless_session` and `start_acp_session` follow.
  - The three error texts stay word for word: `AcpOpenError::Agent` is "could not start the coding agent" over a command and "could not reach the coding agent" over a stream, `AcpOpenError::Session` is "could not open the coding agent".
  - The order stays: MCP servers, session meta, launch, driver, session. The session and the driver still hold the same `ParkedPermissions`.
  - `OpenSession` and `UsageTapSpec` from `api::acp`.
- `AcpUpdate`, `AcpToolStatus` from `api::acp_update`: `conversation_update_frames.rs`, `conversation_recorder.rs`, `tests/conversation_transcript_record.rs`, `tests/permission_record_stream_acceptance.rs`.

Construction sites of `AgentRoster`:

| Site | Change |
|---|---|
| `tddy-session-lifecycle` `connection_service/handler_state.rs` `agent_roster` | pairs the installed launcher with `LocalConversationDrivers` over the host's `fs`, named through its `tddy-core` edge |
| `tddy-session-agents` `svc_provision_agent_clone/clone_host_precheck_tests.rs` | none: it passes `None` |
| `tddy-session-split` `tests/split_room_hosting_port.rs` | none: it passes `None` |

`with_coding_agent_launcher`, `tddy-daemon` and the `tddy-daemon-rpc` suites do not change.

### 4. `tddy-session-agents`: values (P260)

Paths only; each item is in its owner's interface today.

| Item | Owner | Files |
|---|---|---|
| `SessionAgentRecord`, `AgentKindRecord`, `AgentPlacementRecord`, `AgentId`, `AgentIdError` | `tddy-changeset/api` `session_agent` | `agent_host_callbacks`, `agent_placement`, `agent_records`, `agent_roster`, `clone_readiness`, `coding_agent`, `ports`, `roster_replacement`, `seed_codebase`, `session_agent_roster`, `svc_ensure_session_room_for_agents`, `svc_resolve_listed_worktree`, `svc_start_hosted_agent_clone`, `svc_turn_end_reporter`, `workspace_roster`; suites `agent_conversation_system_prompt`, `clone_placement_reattach_acceptance`, `conversation_transcript_record`, `remote_answer_forward_acceptance`, `workspace_roster_admission` |
| `SessionMetadata`, `paired_agent`, `read_session_metadata_on`, `write_session_metadata_on`, `SESSION_METADATA_FILENAME`, `write_initial_tool_session_metadata_on`, `InitialToolSessionMetadataOpts` | `tddy-changeset/api` `session_metadata` | `agent_roster`, `coding_agent`, `peer_session_answer`, `seed_codebase`, `session_agent_roster` and its unit tests, `svc_provision_agent_clone`; suites `agent_conversation_system_prompt`, `clone_placement_reattach_acceptance`, `fs_port`, `remote_answer_forward_acceptance` |
| `AgentActivityRecord`, `append_agent_activity_on`, `STATUS_COMPLETED`, `STATUS_RUNNING` | `tddy-changeset/api` `agent_activity` | `conversation_status`, `session_agent_inference`; suite `agent_session_status_inference_unit` |
| `validate_session_id_segment`, `unified_session_dir_path` | `tddy-changeset/api` `session_lifecycle` | `peer_session_answer`, `session_dir_lookup` |
| `SESSIONS_SUBDIR` | `tddy-session-store/api` `output` | `session_dir_lookup` |
| `SessionActivityStatus` | `tddy-session-activity/rules` `hook_status` | `session_agent_inference`, `session_agent_status`; suite `agent_session_status_inference_unit` |

`tddy_core::testing::a_session_metadata` in `agent_conversation_system_prompt`, `clone_placement_reattach_acceptance` and `remote_answer_forward_acceptance` becomes `SessionMetadata::initial_tool(session_id: String, opts: InitialToolSessionMetadataOpts) -> Self`, the constructor a session start uses, with `agents` and `agents_rev` set where the suite sets them. The two builders differ in the timestamps and in the project id; the suites pass `proj-1`, the old default.

Doc links to `tddy_core` items in `agent_roster.rs` and `session_agent_roster.rs` name the new paths.

### 5. Suite that moves

`tests/headless_coding_agent_opens_as_a_headless_conversation.rs` runs a real CLI script through the real `HeadlessDriver` and `AdapterRegistry::builtin()`. It moves whole to the new `tddy-session-agents/whole/wiring-tests`, over `LocalConversationDrivers`, with every assertion. The new package gets a `BUILD.bazel`, `Cargo.toml` and `README.md` in the shape of `tddy-coding-subagent/whole/wiring-tests`, and its entries in the root `BUILD.bazel`, `Cargo.toml` and `crates.json`. Its label changes in `bazel/acceptance/{flat-deps-fs-session-activity,session-crates,flat-api-github-api,flat-deps-git-program-callers}.txt`.

### 6. Manifests

`tddy-session-agents/BUILD.bazel` swaps the two labels for the four in Boundaries. `Cargo.toml` drops `tddy-core` from both sections and gains `tddy-changeset`, `tddy-session-store` and `tddy-session-activity-rules`; `tddy-agent-backend` stays there, standing in for its interface as in `tddy-coding-subagent`. `tddy-core` depends on all of them today, so no manifest cycle appears. `//:crates_repin` for `Cargo.lock`.

### 7. Gates

Guard; `-Dwarnings` builds and test-target builds of `tddy-agent-backend` with its api, `tddy-session-agents` and its wiring tests; test-target build of `tddy-session-split`; builds of `tddy-session-lifecycle` and `tddy-daemon`, about 10 targets a batch.

## Decisions

- **P257 needs a port, which the node map did not see.** The map says its production code already fits the api. `coding_agent.rs` calls `AcpDriver::spawn`, `AcpDriver::spawn_over`, `open_acp_conversation` and `HeadlessDriver::new`: they start processes and threads, so they cannot move to the api. The fork stays "no": one obvious port.
- **One call opens an ACP conversation, rather than one that starts a driver and one that opens a session.** The caller never uses a driver without its session, and a driver port would put `AcpDriver`'s whole surface in the api. `AcpOpenError` has two cases because the caller words them differently.
- **Two methods for a command and a stream, not `AgentTransport` moved to the api.** That enum belongs to the launcher port in `tddy-coding-subagent`; moving it would repoint `tddy-session-lifecycle` too.
- **The launcher and the drivers share one `Option`.** A roster cannot start an agent with only one of them, so no new "missing port" state exists. Rejected: a second optional field, which needs its own refusal, and a required field, which makes two suites fake a port they never call.
- **`tddy-session-lifecycle` builds the adapter itself**, as #1602 does for `RecordedSessionNames`. It is a deep module, so n80, which cuts P286, has to move this to the wiring. An installer on the session host now would touch `tddy-daemon-rpc`'s test host, which may not name `tddy-agent-backend`.
- **No shared test builder.** `a_session_metadata` lives in the implementation of `tddy-changeset`. #1602 takes the same way out.
- **Contract self-review:** the two deleted files are the two rows of `Rows cut`. Every `tddy_core::` and `tddy_agent_backend::` use in `src` and `tests` was listed and traced: each is in an api or library today, goes through the port in § 1, or is in the suite of § 5. No row is left out.

## Risks

- `tddy-agent-backend/api` is low in the graph: the new module rebuilds much of the workspace once.
- No suite of `tddy-session-agents` asserts the three ACP error texts; `/green` compares them by reading.
- If #1598 lands first, the package of § 5 exists already: this node then moves the rest of the suite into it.

## Follow-up

- n80: move the `LocalConversationDrivers` construction from `tddy-session-lifecycle` to the wiring, with the `SessionNames` adapter.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
