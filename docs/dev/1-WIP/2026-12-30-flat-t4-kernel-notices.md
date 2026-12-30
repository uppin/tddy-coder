# flat-t4 KN: notices, the operator channel and the activity feeds behind tddy-daemon-kernel/api (#flat-t4 28)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-kernel/api` gains the session-notification values, the `OperatorChannel` port and its rule, and ports for the two in-memory broadcast feeds, `AgentActivityHub` and `ConversationFrames`. The feeds themselves stay in the kernel.
- `tddy-daemon-sandbox`, `tddy-host-roster`, `tddy-session-activity` and `tddy-telegram-control` name the api (and the `tddy-daemon-kernel/config` library) only. The hosts that build them inject the feeds and the existing `UserDirs` port.

## Rows cut

P156 `tddy-daemon-sandbox` -> `tddy-daemon-kernel`, P182 `tddy-host-roster` -> `tddy-daemon-kernel`, P248 `tddy-session-activity` -> `tddy-daemon-kernel`, P354 `tddy-telegram-control` -> `tddy-daemon-kernel`.

## Boundaries

- Classes: the kernel and the four callers are deep modules. The new `tddy-session-activity` tests part is `wiring_tests_only`.
- New edges: `tddy-daemon-kernel/api` -> `tddy-accounts/api`, `tddy-changeset/api`, `tddy-ssh-key/api` (interfaces; none leads back to the kernel) and the external crate `anyhow`, already in the workspace. Callers -> `tddy-daemon-kernel/api`; `tddy-session-activity` -> `tddy-accounts/api`, `tddy-ssh-key/api`.
- **No edge from a deep module to another's implementation, and no allowlist row, is added.** No new external crate.
- Size (`lines.py`, production): `tddy-daemon-kernel` 2,225 and its api 1,144 before; about 300 lines move into the api. `tddy-session-activity` 11,215, over the limit; its production does not grow by more than the port fields, and 13 suites leave its 15,863 test lines. Treatment: none here; its split is separate planned work.
- Out of scope: the other kernel callers. P13 (n75), P131 (n83), P261 and P321 (n65), P289 (n80) build on these ports.

## Placement

**Streak:** `#flat-t4` — node 28
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/kernel-notices`
**Why standalone:** it needs no other node.

## Dependencies

No behaviour need on an open node. Shared files with open PRs:

| Node | Shared files | Order |
|---|---|---|
| #1582 | `tddy-telegram-control` (`workflow_spawn.rs`, `mod.rs`, `BUILD.bazel`), `tddy-session-activity/BUILD.bazel`, `telegram_wiring.rs` in `tddy-daemon`. It also moves the suites that build `TelegramWorkflowSpawn` to `whole/wiring-tests` | **This node lands second**: after #1582 the new `user_dirs` field is added where those suites then live |
| #1588 | `tddy-session-activity` (P256), `tddy-host-roster` (P187), per its plan | whoever lands second rebases |
| #1589 | `tddy-host-roster` (P183), `tddy-telegram-control` (P355), per its plan | the same |
| #1590 | `tddy-daemon-sandbox` (P155), per its plan | the same |
| #1592 (n27) | `tddy-daemon-sandbox` `BUILD.bazel` and `action_service.rs`; it moves `action_service_acceptance.rs` to the crate's wiring tests | the same; imports only |

Needed by: n65, n70, n75, n83.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes the four row files, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. No stub code is published. This PR must not merge before `/green`.

## Green wave

**Wave:** 1
**Greenable independently:** yes, though starting after #1582 lands avoids redoing the Telegram suites
**Blocks:** n65, n70, n75, n83

## Plan

### 1. Values and the operator port move to the api

- `src/session_notification.rs` -> `api/session_notification.rs`, whole: `SessionNotification`, `SessionNotificationKind`, `SessionNotificationSource` (with `is_a_sessions_own(self) -> bool` and `reaches_the_operator(self) -> bool`), `NotificationLevel`, `AgentNotification`, `QuestionNotice`, `QuestionNoticeItem`, `QuestionNoticeOption`, `SessionEndNotice`, `PassphraseNotice`, `PassphraseKind`, `CaptureNotice`, `SessionMessage`. Its re-exports of `VaultOperation` and `KeyOperation` go; readers name `tddy-accounts/api` and `tddy-ssh-key/api`: `streams.rs` in `tddy-session-activity`, `passphrase_notices.rs` and its suite in `tddy-session-lifecycle`, and one test support file of `tddy-desktop`.
- `src/operator_channel.rs` -> `api/operator_channel.rs`, whole:

```rust
#[async_trait]
pub trait OperatorChannel: Send + Sync {
    fn id(&self) -> &'static str;
    fn follows_presenter_events(&self) -> bool { true }
    async fn on_presenter_event(&self, session_id: &str, event: &ServerMessage) -> anyhow::Result<()>;
    fn wants_notification(&self, notification: &SessionNotification) -> bool;
    async fn on_notification(&self, notification: &SessionNotification) -> anyhow::Result<()>;
}
pub type SharedOperatorChannel = Arc<dyn OperatorChannel>;
pub struct NoOperatorChannel;
pub fn awaits_operator(mode_changed: &ModeChanged) -> bool;
```

- `ConversationFrame { pub seq: u64, pub frame: AcpAgentMessage }`, `SeenToolCall { pub tool_name: String, pub call_id: String, pub started_unix_ms: u64 }` and `ToolCallSource { Hooks, Transcript }` move to the api.

### 2. Ports for the feeds

Signatures are the hub's own (`Receiver` is `tokio::sync::broadcast::Receiver`, which the api already may name):

```rust
/// All the jail bridge needs.
pub trait AgentActivitySink: Send + Sync {
    fn publish(&self, session_id: &str, record: AgentActivityRecord);
}
pub trait AgentActivity: AgentActivitySink {
    fn subscribe(&self, session_id: &str) -> Receiver<AgentActivityRecord>;
    fn subscribe_frames(&self, session_id: &str) -> Receiver<AcpAgentMessage>;
    fn publish_frame(&self, session_id: &str, frame: AcpAgentMessage);
    fn push_pending(&self, session_id: &str, call_id: &str);
    fn pop_pending(&self, session_id: &str) -> Option<String>;
    fn first_time_spoken(&self, session_id: &str, message: &str) -> bool;
    fn tool_turns(&self) -> &dyn ToolTurnPairs;
}
pub trait ToolTurnPairs: Send + Sync {
    fn saw(&self, session_id: &str, source: ToolCallSource, call: SeenToolCall) -> Option<SeenToolCall>;
    fn adopted_id(&self, session_id: &str, call_id: &str) -> Option<String>;
    fn earliest_unreached_hook_call(&self, session_id: &str) -> Option<u64>;
    fn hooks_turn_ended(&self, session_id: &str, at_unix_ms: u64);
    fn transcript_turn_ended(&self, session_id: &str);
}
pub trait ConversationFrameFeed: Send + Sync {
    fn subscribe(&self, session_id: &str, conversation_id: &str) -> Receiver<ConversationFrame>;
    fn publish(&self, session_id: &str, conversation_id: &str, frame: ConversationFrame);
}
```

The kernel implements them on `AgentActivityHub`, `ToolTurns` and `ConversationFrames`. Callers that keep their kernel row (`tddy-session-agents`, `tddy-agent-launch`, `tddy-session-lifecycle`) keep the concrete types and import the traits.

### 3. Callers

- **P182**: `src/activity.rs`, `src/activity/events.rs`: paths only.
- **P156**: `src/{action_service,task_service,tab_jails,sandbox_session,jail_host_bridge}.rs`. `SessionUserResolver`, `LiveSessions`, `CommonRoom`, `now_unix_ms` and `peer_calls::forward_cancel_task` are in the api already. The three `Arc<AgentActivityHub>` positions of `jail_host_bridge.rs` become `Arc<dyn AgentActivitySink>`; three in-crate tests of `sandbox_session.rs` take a small recording sink. The suites change paths only.
- **P354**: `src/{agent_notification_telegram,question_alert,telegram_notifier,telegram_session_subscriber}.rs`, `src/telegram_session_control/{mod,workflow_spawn}.rs`. `config::*` becomes `tddy_daemon_kernel_config::*`, a library already in its deps. `TelegramWorkflowSpawn` gains `user_dirs: Arc<dyn UserDirs>` for its two `projects_path_for_user` calls; `tddy-daemon/src/runtime/telegram_wiring.rs` passes `OsUserDirs`, and the suites a fixture. The crate's 19 suites that name the kernel change imports.
- **P248**: 32 files under `src/`, mostly `now_unix_ms`, notification values and `LiveSessions`.
  - `ActivityPorts`: `activity: Arc<dyn AgentActivity>`, `conversation_frames: Arc<dyn ConversationFrameFeed>`, new `user_dirs: Arc<dyn UserDirs>`. `PresenterObserverDeps`: new `user_dirs`. `conversation_replay.rs` takes `&dyn ConversationFrameFeed`.
  - Injector: `tddy-session-lifecycle` (`svc_activity_ports.rs`, `handler_state.rs`), which keeps its own kernel row until n80.
  - `user_sessions_path.rs` drops its re-export of the four kernel resolvers and `tddy_data_root_matching_child`, whose one caller is `telegram_wiring.rs`. `svc_pr_status_for_caller.rs` in `tddy-agent-launch` (2 sites) and that wiring name the kernel directly. `username_for_uid` stays.
  - `session_notifications.rs` drops its re-export of the three notification types. Users repoint to the api: `tddy-daemon-rpc` (16 files), `tddy-agent-launch` (2), `tddy-session-lifecycle` (1), and this crate's 15 suites. `tddy-session-lifecycle/src/session_notifications.rs` re-exports the module by glob, so the users of the types through it repoint too: `tddy-session-lifecycle` itself, `tddy-daemon` (2 files), `tddy-desktop` (2 test files) and `tddy-telegram-control/whole` (1). Those manifests gain the api where it is missing.

### 4. Suites that move

13 suites build `ActivityPorts` over the real hub and assert what it does. They go to a new `tddy-session-activity/whole/wiring-tests`: `claude_cli_transcript_messages`, `conversation_rotation_record`, `cross_host_presence_unit`, `cursor_transcript_activity`, `idle_transition_events_acceptance`, `model_report_record`, `operator_notification_acceptance`, `own_session_rename_acceptance`, `own_session_ssh_key_acceptance`, `pending_question_capture_acceptance`, `permission_answer_acceptance`, `question_answer_acceptance`, `session_usage_stream_acceptance`. The other suites that name the kernel change paths only.

Registration of the part: root `Cargo.toml`, root `BUILD.bazel`, `crates.json`.

### 5. Gates

Guard; `-Dwarnings` builds and tests of `tddy-daemon-kernel` and its api, `tddy-daemon-sandbox`, `tddy-host-roster`, `tddy-session-activity`, `tddy-telegram-control` and their wiring parts; builds of `tddy-session-agents`, `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc` and `tddy-daemon` where edited, about 10 targets a batch.

## Decisions

- **The feeds become ports; their mutexes and senders stay in the kernel** (the fork in the node map). An api keeps no state.
- **`AgentActivitySink` is split from `AgentActivity`.** The jail bridge only publishes, so its tests fake one method instead of eight.
- **The 13 suites move rather than get a fake.** They assert pairing and de-duplication the hub does. A library for tests cannot hold a copy either: the record type is in an interface, which such a library may not depend on.
- **The kernel keeps re-exporting its own api.** The guide asks for this of an implementation, and it leaves about 200 other files unchanged. The re-exports that go are the ones `tddy-session-activity` makes of another crate's names.
- **`UserDirs` is injected although every call passes `Some(data_dir)`.** Returning that directory inline would copy the kernel's path rule into two crates.
- **`awaits_operator` and `NoOperatorChannel` go to the api.** The first is a pure rule over a message, the second holds nothing; `NoHeldSessions` is the precedent.
- **`/green`: the hub and the frames keep their inherent methods, and the trait impls delegate to them** (replaces "callers ... import the traits" of Plan §2). Callers of the concrete types need no edit; moving the bodies into the impls would have added a trait import to each.
- **`/green`: callers outside the four deep modules name the types through `tddy_daemon_kernel::session_notification`**, which they already depend on, rather than gaining the api as a second dependency. `KeyOperation` is named from `tddy-ssh-key/api`.
- **`/green`: one more caller than planned** named `tddy_data_root_matching_child` through the dropped re-export (`tddy-daemon/src/runtime/mount.rs`), and `tddy-daemon-rpc` named the four resolvers through `tddy-session-lifecycle`; both name the kernel now.
- **`LOCKED_ROWS` in `guard_test.py` is not edited.** The file and `allowlist/README.md` both say a cut deletes only the row's file.
- **Contract self-review:** the four deleted files are the four rows of `Rows cut`. Every kernel name the four callers use was checked against the api, the config library or an item of the Plan. No row is left out: P248 is the largest, but its spread is imports, two structs and one new tests part.

## Risks

- `tddy-daemon-kernel/api` rebuilds all its users when the notification values change, and it now also rebuilds on `tddy-changeset/api`.
- Passing a concrete hub where `Arc<dyn ..>` is expected fails to infer through `Arc::clone(&hub)`; those sites need `hub.clone()` or a typed binding.
- `tests/telegram_extraction_shape.rs` in the kernel reads other crates' sources and manifests by text; it must stay green after the moves.

## TODO

- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut`
- [x] `/green`: implement per `## Plan`, guard green, scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
