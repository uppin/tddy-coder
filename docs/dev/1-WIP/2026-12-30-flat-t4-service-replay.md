# flat-t4 SR: the transcript replay becomes a library, and three callers leave tddy-service (#flat-t4 35)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- New contract part `packages/tddy-service/acp` (`tddy-service-acp`): the generated messages of `tddy/acp/v1/acp.proto`, and nothing else.
- New library part `packages/tddy-service/replay` (`tddy-service-replay`): the session's replayable transcript. It holds the codec of `acp-transcript.jsonl`, the merge with `agent-activity.jsonl`, the subagent fold, paging, and the frame builders. All file access is through the `Fs` port it is handed.
- `tddy-service-interface` gains the mapping of an activity record onto its wire message. It loses the ACP messages and builders.
- `tddy-daemon-livekit`, `tddy-session-activity` and `tddy-session-agents` use these three and stop depending on `tddy-service`.

## Rows cut

P118 `tddy-daemon-livekit`, P253 `tddy-session-activity`, P267 `tddy-session-agents`, each -> `tddy-service`.

**Left out:** none.

## Boundaries

- Classes: `tddy-service` and the callers are deep modules, `tddy-service-interface` is an interface, `tddy-changeset-format` a library. New rows in `crates.json`: `tddy-service-acp` (`contract`), `tddy-service-replay` (`library`). The note of `tddy-service-interface` drops "the pure frame builders" of ACP.
- New edges:
  - `tddy-service-replay` -> `tddy-service-acp`, `tddy-changeset-format`, `tddy-fs/contract`
  - `tddy-service-interface` -> `tddy-service-acp`, `tddy-changeset-format`
  - `tddy-agent-backend` -> `tddy-changeset-format`
  - `tddy-service`, `tddy-session-activity`, `tddy-session-agents`, `tddy-coder`, `tddy-daemon-rpc`, `tddy-session-lifecycle`, `tddy-daemon-kernel`, `tddy-model-registry` -> the two parts, each only what it names
  - the three callers -> `tddy-service-interface`
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate: `tddy-service-interface` takes `serde_json`, which the workspace has.
- `tddy-service` drops `tddy-fs/contract`, `serde` and `serde_json` from its production dependencies.
- Size (`lines.py`, production): `tddy-service` 2,616 loses about 600 lines to the library, which starts at about 750 with the 140 of the interface's builders. `tddy-service-interface` 692 and `tddy-changeset-format` 2,172 change by less than 150. Over the limit already: `tddy-session-activity` 11,214, `tddy-daemon-rpc` 25,559, `tddy-session-lifecycle` 19,733; each gets path changes only. Treatment: none.

## Placement

**Streak:** `#flat-t4` — node 35
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/service-replay`
**Why standalone:** it needs no open node.

## Dependencies

No behaviour need on an open node. Shared files:

| PR | Shared files | Order |
|---|---|---|
| #1593 (n28, draft) | **The real overlap: it edits `tddy-session-activity` heavily.** Shared there: `BUILD.bazel`, `Cargo.toml`, `lib.rs`, `answers/question.rs`, `path_access.rs`, `presenter_observer_task.rs`, `session_notifications.rs`, `streams.rs`, `service.rs` and `service/{conversation_replay,conversation_rotation,hook_reports,operator_notifications,rpc,transcript_lines,transcript_messages}.rs`. It moves 13 suites, which all name `tddy_service`, to a new `tddy-session-activity/whole/wiring-tests`. It also moves the kernel's `conversation_frames.rs` and `agent_activity.rs` to `tddy-daemon-kernel/api`, where they name `AcpAgentMessage` | **this node lands second.** Then the kernel's `:api` takes `tddy-service-acp`, and the moved suites are edited in the wiring part. A wiring part may keep `tddy-service`, but its `acp_replay` paths are gone, so the edit is needed all the same |
| #1598 (n26, draft) | `tddy-session-activity` `BUILD.bazel`, `Cargo.toml`, `service.rs`, `service/{rpc,model_report,usage_pollers}.rs`; `tddy-session-agents` manifests and `coding_agent.rs`; manifests of `tddy-agent-backend`; `svc_activity_ports.rs` is not edited here | import lines beside changed code; whoever lands second rebases |
| #1592 (n27, draft) | manifests of `tddy-coder`, `tddy-daemon-rpc`, `tddy-session-lifecycle`; `bazel/acceptance/flat-api-service-interface.txt`; root manifests; `crates.json` | neighbouring lines; whoever lands second rebases |
| #1597 (n36) | `Cargo.lock`, `crates.json` | whoever lands second rebases |
| #1595 (n58, draft) | none by its plan | |

Needed by: n79 (P302) and n83 (P143). Both are mostly path changes to `tddy-service-interface`, and take the replay from the library.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the three row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes; best started after #1593 lands
**Blocks:** n79, n83

## Plan

### 1. The contract part `tddy-service/acp`

- `proto/tddy/acp/v1/acp.proto` moves here from `tddy-service-interface/proto`. `build.rs` runs `prost-build` on it with no service generator, so the part depends on no crate of the repository. `src/lib.rs` has one module, `tddy_service_acp::proto`, with every message and enum of `tddy.acp.v1`.
- `AcpService` and `AcpServiceServer` stay in `tddy_service_interface::proto::acp`. That pass of `build/core_services.rs` reads the moved file and gets `.extern_path(".tddy.acp.v1", "::tddy_service_acp::proto")`, the shape its tonic passes already use for a whole package. The part exports the `.proto`; the interface names it in `build_script_data`, as `tddy-e2e/wire` does.
- `scripts/generated-code.manifest` gains a second root, `../tddy-service/acp/proto`, for `tddy-client-web` and for `tddy-rust-typescript-tests`. The committed TypeScript does not change; `scripts/generated-code.sh check` proves it.
- `acp.proto` is not in the reflection descriptor set today, so that set does not change.

### 2. The library part `tddy-service/replay`

Three modules, under the names they have in `tddy-service`, with their unit tests. Signatures are unchanged.

`acp_replay`, from `tddy-service/src/acp_replay.rs`, and the first two from `tddy-service-interface/src/acp_replay.rs`:

```rust
pub fn session_update_frame(update: SessionUpdate, at_unix_ms: i64) -> AcpAgentMessage;
pub fn agent_text_frame(text: &str, at_unix_ms: i64) -> AcpAgentMessage;
pub const ACP_TRANSCRIPT_FILENAME: &str = "acp-transcript.jsonl";
pub const DEFAULT_REPLAY_PAGE_SIZE: usize = 100;
pub struct TranscriptPage<'a> { pub first_seq: u64, pub frames: &'a [AcpAgentMessage], pub at_oldest: bool }
pub struct ToolCallDetail { pub raw_input: Option<String>, pub raw_output: Option<String> }
pub fn serialize_frame(frame: &AcpAgentMessage) -> String;
pub fn deserialize_frames(contents: &str) -> Vec<AcpAgentMessage>;
pub fn append_acp_frame_on(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path, frame: &AcpAgentMessage) -> io::Result<()>;
pub fn read_acp_transcript_on(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> io::Result<Vec<AcpAgentMessage>>;
pub fn read_session_transcript(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> io::Result<Vec<AcpAgentMessage>>;
pub fn frame_timestamp(frame: &AcpAgentMessage) -> i64;
pub fn tool_call_id_of(frame: &AcpAgentMessage) -> Option<&str>;
pub fn tool_call_ids(frames: &[AcpAgentMessage]) -> std::collections::HashSet<String>;
pub fn count_activity_entries(frames: &[AcpAgentMessage]) -> u64;
pub fn tail_page(frames: &[AcpAgentMessage], page_size: usize) -> TranscriptPage<'_>;
pub fn page_before(frames: &[AcpAgentMessage], before_seq: u64, page_size: usize) -> TranscriptPage<'_>;
pub fn tool_use_frame(id: u64, tool_name: &str, input: &serde_json::Value, status: ToolCallStatus, at_unix_ms: i64) -> AcpAgentMessage;
pub fn frame_for_agent_activity(record: &AgentActivityRecord) -> AcpAgentMessage;
pub fn strip_tool_body(frame: &AcpAgentMessage) -> AcpAgentMessage;
pub fn tool_call_detail(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path, tool_call_id: &str) -> io::Result<Option<ToolCallDetail>>;
pub fn tool_call_detail_in(frames: &[AcpAgentMessage], tool_call_id: &str) -> Option<ToolCallDetail>;
```

`subagent_conversation_replay`, whole:

```rust
pub const SUBAGENT_TOOL_CALL_PREFIX: &str = "subagent:";
pub const SUBAGENT_TOOL_NAME_PREFIX: &str = "mcp__tddy-tools__subagent_";
pub const AWAITING_USER: &str = "awaitingUser";
pub const CONVERSATION_ROW_TOOL_NAME: &str = "subagent_conversation";
pub const CONVERSATION_ROW_SOURCE: &str = "subagent-status";
pub const CONVERSATION_ROW_CALL_PREFIX: &str = "subagent-conversation:";
pub struct SubagentEntry { pub tool_call_id: String, pub title: String, pub status: ToolCallStatus }
pub fn conversation_transcript_dir(session_dir: &Path, conversation_id: &str) -> PathBuf;
pub fn append_conversation_frame(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path, conversation_id: &str, frame: &AcpAgentMessage) -> io::Result<()>;
pub fn read_conversation_transcript(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path, conversation_id: &str) -> io::Result<Option<Vec<AcpAgentMessage>>>;
pub fn fold_subagent_calls(frames: Vec<AcpAgentMessage>) -> Vec<AcpAgentMessage>;
pub fn subagent_entry_of(record: &AgentActivityRecord) -> Option<SubagentEntry>;
pub fn conversation_row_call_id(conversation_id: &str) -> String;
pub fn conversation_row_entry(record: &AgentActivityRecord) -> Option<SubagentEntry>;
```

`convert_acp`, whole, from `tddy-service-interface/src/convert_acp.rs`:

```rust
pub fn agent_message_chunk(text: String) -> SessionUpdate;
pub fn user_message_chunk(text: String) -> SessionUpdate;
pub fn agent_thought_chunk(text: String) -> SessionUpdate;
pub fn activity_tool_call(text: String) -> SessionUpdate;
pub fn tool_call_started(id: u64, title: &str) -> SessionUpdate;
pub fn tool_call_completed(id: u64) -> SessionUpdate;
pub fn tool_call_progress(id: u64) -> SessionUpdate;
pub fn plan_entry(content: String, status: PlanEntryStatus) -> PlanEntry;
pub fn plan_update(entries: &[PlanEntry]) -> SessionUpdate;
pub fn session_update_message(session_id: &str, update: SessionUpdate) -> AcpAgentMessage;
pub fn prompt_response(id: u64, stop_reason: StopReason) -> AcpAgentMessage;
pub fn prompt_text(blocks: &[ContentBlock]) -> String;
```

Two things the replay takes through `tddy-core` today need their owner named:

- `AgentActivityRecord`, `STATUS_*` and `read_agent_activity_on` are in `tddy_changeset_format::agent_activity`.
- `tool_use_detail(name: &str, input: &serde_json::Value) -> Option<String>` is in `tddy-agent-backend/src/stream/claude.rs`, a deep module. It moves to `tddy_changeset_format::agent_activity`, beside `declared_paths(tool_name, input, worktree_root)`, with `file_path_display`, `line_range_suffix`, `truncate_description` and its three unit tests. `truncate_description` becomes `pub`: `claude.rs` cuts two task descriptions with it. `claude.rs` and `backend/headless_driver/stream_json.rs` import both.

Registration of both parts: root `Cargo.toml` members, root `BUILD.bazel` (package list and cargo files), `crates.json`, a `README.md` each. The library gets its own copy of `tests/fs_port.rs`.

### 3. `tddy-service-interface`

- New module `agent_activity`:

```rust
impl From<tddy_changeset_format::agent_activity::AgentActivityRecord> for proto::activity::AgentActivityRecord { … }
pub fn json_to_proto_value(value: &serde_json::Value) -> Option<prost_types::Value>;
```

  Both come from `tddy-service/src/lib.rs`, with the seven `json_to_proto_value` unit tests. The `From` is today's `agent_activity_to_proto(record: AgentActivityRecord) -> proto::activity::AgentActivityRecord`.
- `acp_replay` and `convert_acp` leave.

### 4. `tddy-service`

- `acp_replay`, `subagent_conversation_replay`, `agent_activity_to_proto` and `json_to_proto_value` leave, with no re-export. So do the builders that `convert_acp.rs` re-exports; the file imports them.
- `convert_acp.rs`, `service_acp.rs` and `integration_tests.rs` name `tddy_service_acp::proto`; the served trait stays in the interface.
- Four suites move to `tddy-service/replay/tests`: `awaiting_user_fold_acceptance.rs`, `conversation_row_fold_acceptance.rs`, `conversation_row_source_marker.rs`, `subagent_conversation_replay_acceptance.rs`. Their labels in `bazel/acceptance/{codegen,flat-api-service-interface,flat-deps-dead-edges,flat-deps-fs-agent-backend-crates}.txt` follow.

### 5. Every use the three callers make

"Interface" is `tddy_service_interface`, "acp" `tddy_service_acp::proto`, "replay" `tddy_service_replay`. The module path after the crate name stays the same unless the table says otherwise.

| Row | Use | Where | Goes to |
|---|---|---|---|
| P118 | `proto::{livekit, project, loopback_tunnel, session_admission, session_room, worktree_activity}` | 11 files of `src`; `tests/{stream_livekit_rooms_rpc,worktree_activity}.rs` | interface |
| P118 | `proto::activity::AgentActivityRecord` | `tests/session_activity_frame_acceptance.rs` | interface |
| P118 | `LiveKitServiceServer` | `src/livekit_service.rs` | interface, as `proto::livekit::LiveKitServiceServer` |
| P118 | `may_be_daemon_discovery_identity` | `src/livekit_peer_discovery/peer_registry.rs` | interface |
| P118 | `session_activity::{SESSION_ACTIVITY_TOPIC, next_tick}`, `session_agents::SESSION_AGENTS_TOPIC`, `worktree_activity::{WORKTREE_ACTIVITY_TOPIC, format_worktree_activity_for_log}` | `src/agent_room_ports.rs`, `src/session_room.rs`, `src/session_room/{poll,poll/uncommitted,registry/opening}.rs`, `tests/worktree_activity.rs` | interface |
| P118 | `agent_activity_to_proto` | `src/session_activity_feed.rs`, `tests/session_activity_frame_acceptance.rs` | the `From` of the interface |
| P253 | `gen::{ServerMessage, ObserveRequest, AppModeProto, AppModeSelect, ModeChanged, EmptyPresenterIntent, the four Answer… and Submit… requests, server_message, app_mode_proto, presenter_intent_client, presenter_observer_client}` | `src/{presenter_intent_client,presenter_observer_task,session_notifications}.rs`, `tests/operator_channel_subscriber_acceptance.rs` | interface |
| P253 | `proto::activity` (messages, `ActivityService`), `proto::session` | 16 files of `src`, 18 suites | interface |
| P253 | `session_activity::{next_tick, FIRST_TICK, NO_TICK}` | `src/lib.rs` | interface |
| P253 | `proto::acp::{AcpAgentMessage, SessionUpdate, ContentChunk, acp_agent_message, content_block, session_update}` | `src/streams.rs`, `src/service/{conversation_replay,rpc,transcript_lines}.rs`, `tests/{claude_cli_transcript_messages,cursor_transcript_activity}.rs` | acp |
| P253 | `acp_replay::{read_session_transcript, count_activity_entries, tool_call_ids, tail_page, page_before, tool_call_detail, tool_call_detail_in, strip_tool_body, tool_call_id_of, frame_for_agent_activity, frame_timestamp, append_acp_frame_on, session_update_frame}` | `src/streams.rs`, `src/service/{conversation_replay,rpc,transcript_lines,transcript_messages}.rs`, the same two suites | replay |
| P253 | `subagent_conversation_replay::read_conversation_transcript`; `convert_acp::{agent_message_chunk, user_message_chunk}` | `src/service/{conversation_replay,transcript_lines}.rs` | replay |
| P253 | `agent_activity_to_proto` | `src/streams.rs`, `src/service/rpc.rs` | the `From` of the interface |
| P267 | `proto::{session_agents_svc, exec_tools, session, types, catalog, activity, session_admission, worktree_activity}`, with the served trait `SessionAgentService` | 23 files of `src`, 6 suites | interface |
| P267 | `session_agents::{IN_JAIL_RELAYABLE, SESSION_AGENT_SERVICE, SESSION_AGENTS_TOPIC}`, `session_activity::{SESSION_ACTIVITY_TOPIC, ACTIVITY_SERVICE}`, `worktree_activity::WORKTREE_ACTIVITY_TOPIC` | `src/{lib,roster_broadcast,session_agent_clone}.rs` | interface |
| P267 | `proto::acp` messages and enums | `src/{conversation_recorder,conversation_transcript,conversation_update_frames,session_agent_inference}.rs`, 4 suites | acp |
| P267 | `acp_replay::{read_acp_transcript_on, read_session_transcript, frame_for_agent_activity, agent_text_frame, session_update_frame}`; in tests `append_acp_frame_on`, `tool_use_frame`, `tool_call_detail_in` | the same four files; `tests/{agent_session_status_inference_unit,permission_record_stream_acceptance}.rs` | replay |
| P267 | `subagent_conversation_replay::{append_conversation_frame, conversation_transcript_dir, conversation_row_call_id, CONVERSATION_ROW_SOURCE, CONVERSATION_ROW_TOOL_NAME}`; in tests `read_conversation_transcript` | `src/{conversation_recorder,conversation_status,conversation_transcript}.rs`; `tests/{conversation_transcript_record,permission_record_stream_acceptance,permission_transcript_frames_acceptance}.rs` | replay |
| P267 | `convert_acp::{prompt_response, user_message_chunk}` | `src/conversation_transcript.rs` | replay |

No suite of the three callers moves: each names only the interface and the two parts afterwards. The manifests of the three drop `tddy-service`.

### 6. The other callers of what moves

They keep their rows. Only the paths of the moved items change.

| Crate | Files |
|---|---|
| `tddy-coder` (P80) | `src/session_participant/{acp_transcript,activity_service}.rs` |
| `tddy-daemon-rpc` (P143) | `src/exec_tool/project_home_session_follow.rs`; `tests/{cancel_actor_is_authenticated_acceptance,cancel_actor_principal_acceptance,cancel_records_refusal_acceptance,headless_failed_open_leaves_nothing_behind,waiting_state_record_acceptance}.rs` |
| `tddy-session-lifecycle` (P302) | `src/connection_service/{agent_activity_unit_tests,conversation_replay_unit_tests}.rs`, `tests/agent_session_status_inference_acceptance.rs` |
| `tddy-daemon-kernel` | `src/{conversation_frames,lib}.rs`; after #1593 also `api/{conversation_frames,agent_activity}.rs` |
| `tddy-model-registry` | `src/acp_service.rs`, `tests/model_acp_service_acceptance.rs` |
| `tddy-livekit-compat-tests` | `tests/acp_session_livekit.rs` |

### 7. Gates

Guard. `-Dwarnings` builds and tests of the two parts, `tddy-changeset-format`, `tddy-service-interface`, `tddy-service`, `tddy-agent-backend` and the three callers. Builds of the crates of § 6 with the test targets named there; `tddy-session-lifecycle-unit` and the two `tddy-daemon-rpc` batches from a clean base. `scripts/generated-code.sh check`. `//:crates_repin` for `Cargo.lock`.

## Decisions

- **The replay is a library, not a port and not part of an api** (the fork in the node map). It reads and folds, so an api may not hold it. As a port it would send the six caller suites that read a real transcript to wiring tests and add an injected object to the callers' services, only to forward to the `Fs` the callers already hold. It keeps nothing between calls, gives the same frames for the same files, and is the codec of a file format used by five modules: the shape of `tddy-changeset-format`.
- **It is a part of `tddy-service`, not of `tddy-session-activity`** (the other half of the fork). `tddy-coder` writes and replays the same transcript and does not depend on `tddy-session-activity`.
- **The ACP messages become a contract, because a library may not depend on an interface.** The guard refuses `tddy-service-replay` -> `tddy-service-interface`, and no row can permit it. "A type that a library needs belongs to a library" is its own advice. `tddy-build/proto` is the precedent for a contract part that owns a build script. Reclassifying `tddy-service-interface` was refused: its name fixes its class.
- **Messages only.** With the `AcpService` trait and server the part would depend on `tddy-rpc`, and the library chain replay -> acp -> `tddy-rpc` -> `tddy-limits` would be three hops, over the target of two. It would also take the served trait away from the interface, where every other one is.
- **`acp.proto` moves instead of being read in place.** The guard would see the contract depend on a file target of the interface.
- **The activity mapping is a `From` in the interface.** It converts plain data into the interface's own message, by copying fields. An api of `tddy-service` holding one function was refused, as was a copy in each caller. The cost is the edge `tddy-service-interface` -> `tddy-changeset-format`: a change in that library now also rebuilds the interface and what is above it. Master changed the library twice in the last 40 days.
- **`json_to_proto_value` stays a public function**, because `tddy-coder`'s test asserts with it. The orphan rule forbids a `From` between two foreign types.
- **`tool_use_detail` goes to `tddy-changeset-format`**, not to the replay library: `tddy-agent-backend` needs it too, and its stream parser should not depend on the transcript.
- **No re-export is left** in `tddy-service` or `tddy-service-interface`, so § 6 is part of this node.
- **`LOCKED_ROWS` is not edited**; the allowlist README says a cut deletes only the row's file.
- **Contract self-review:** the three deleted files are the three rows of `Rows cut`. § 5 comes from a grep of `tddy_service` over each caller's `src`, `api` and `tests`; the hits it leaves out are comments. § 6 comes from a second grep, for the moved items and `proto::acp` over all packages. The guard result is in the PR.

## Risks

- The whole-package `extern_path` on the pass that generates `AcpService` was read, not compiled: `prost-build` 0.13.5 skips a message or enum whose package is extern and still writes the service. If it surprises, `rpc_remote` in the same file does it message by message.
- #1593 is being implemented and edits half of the `tddy-session-activity` files of § 5. Starting `/green` after it lands avoids doing them twice.
- `truncate_description` cuts at a byte offset, so a long `Bash` command with a non-ASCII character at the cut panics. The defect is on master and moves unchanged. The fix is one call to `cut_on_a_char_boundary`, which is in the same library; it changes behaviour, so it needs a test and its own commit.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
