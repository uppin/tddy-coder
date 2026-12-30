# `activity.ActivityService` — the eleven methods and their ports

## Role

`tddy-session-activity` serves the twelve RPCs of families M and N: what an agent is doing, what a
session's status is, and the transcript of both. The coordinate and the crate both arrived with
`#unbundle` node 7, which moved the families off `connection.ConnectionService` (50 methods → 33)
along with the notification bus.

| Method | Kind | Answers from |
|---|---|---|
| `ReportSessionStatus` | unary | a hook's per-session `hook_token`, not a session token; a `WaitingForInput` report carrying `tool_name` (a `PermissionRequest` or `PreToolUse(AskUserQuestion)`) records the structured question in `pending-question.json` under a new `request_id`, sets `pending_elicitation`, answers with the id and publishes one `PendingQuestion` notification; a `WaitingForInput` with no tool keeps a structured question still pending (the follow-up `Notification`, whose status notification carries the question) or else records nothing — the session is waiting for input with nothing to answer (Claude's `idle_prompt`), so `pending-question.json` is never written without a `request_id`; any other report clears both. A malformed question is refused before anything is written (`pending_question_record`, `pending_question_notice`) |
| `ReportOperatorNotification` | unary | the same hook token, after the same capability check (the session's agent declares `operator_notify`); a session that recorded no token is refused. Validates the title (1–200 characters after trimming) and body (≤ 2,000) first — `INVALID_ARGUMENT`, never truncation — then publishes one `AttentionRequired` / `Agent` notification carrying an `AgentNotification` (`service/operator_notifications.rs`). Not routed to a peer: `tddy-tools notify` runs on the host that holds its session |
| `RenameOwnSession` | unary | the same hook token, after the same capability check as `ReportOperatorNotification` (`operator_notify` — the capability under which a launch exports the environment `tddy-tools` reads), so an agent names its own session and no other. Records or clears `display_name` through the `SessionNames` port (`tddy-changeset`'s `:api`; the wiring hands over `RecordedSessionNames` with `with_session_names`) and answers the name as recorded; a refused name (over 80 characters, or a control character) is `INVALID_ARGUMENT` with the reason, and a host with no port wired answers `FAILED_PRECONDITION` (`service/own_session_name.rs`). Not routed to a peer: `tddy-tools rename-session` runs on the host that holds its session |
| `SettleOwnSshKey` | unary | the same hook token, for **any** CLI agent session that recorded one — no `operator_notify` check (an agent without that capability still runs git). Hands the request to the host's `OwnSessionSshKeys` port, which settles a session on this daemon host (no recorded target) or on its target, and maps the outcome to `READY` / `REFUSED` / `EXPIRED` / `CANCELLED`; a `READY` carries `agent_socket`, the daemon-host agent the key was loaded into (empty for a passphraseless key, a forwarded agent or a target session). A session that recorded no token, or a wrong one, is refused (`service/own_session_ssh_key.rs`) |
| `AwaitQuestionAnswer` | unary, long-held | the same hook token, for a session whose agent declares `ask_user_question`. `NO_ORCHESTRATOR` at once unless the session's changeset names an `orchestrator_session_id` whose main terminal `AnswerWaitPorts::presence` reports active on the daemon it runs on — the gate passes `None` when the changeset names no host, an empty one or this one, and `Some(orchestrator_daemon_instance_id)` otherwise; refuses a `request_id` that is not the pending question, or not a permission; otherwise opens a waiter in `PendingAnswers` and holds the call for at most the session's answer wait (`answer_wait::session_answer_wait`) → `ANSWERED` or `TIMED_OUT` (`service/question_answers.rs`). Not routed to a peer: the hook waits on the host that holds its session |
| `IsSessionTerminalServed` | unary, peer-only | no token: refused `PERMISSION_DENIED` unless it arrived over `RequestTransport::LiveKit` (stamped by the listener's `ServerEngine`, never by the caller). Answers `served` from this daemon's own terminals (`presence.is_active(session_id, None)`), so it is never forwarded again; `PeerRoutedActivity` delegates it locally (`service/question_answers.rs`) |
| `ReportAgentActivity` | unary | the same hook token; pairs a PreToolUse row to its PostToolUse row by the report's `tool_use_id` when the agent names the call, else mints a `call_id` and pairs by arrival order |
| `StreamSessionActivity` | server-stream | the persisted activity log, then the live hub |
| `StreamSessionUsage` | server-stream | the session's per-conversation token usage: its spec's `usage:` binding (`ActivityPorts::usage_bindings`) evaluated against the `usage-context.json` its launch recorded (`tddy_usage::gather_session_usage_for`), by one poller per session shared between its subscribers (`service/usage_pollers.rs`). The current snapshot first, then each changed one; the poller re-evaluates every 2 s and stops when its last subscriber's stream is dropped. Refused by `PeerRoutedActivity` when addressed at a peer, like `StreamSessionActivity`. Not served by `tddy-coder`'s session participant (see *The second server*) |
| `StreamSessionNotifications` | server-stream | this host's notification bus, scoped to the caller's OS user |
| `StreamAgentActivityDelta` | server-stream | the per-session delta ring the session room measured |
| `StreamAcpReplay` | server-stream | the ACP transcript, then the live broadcast |
| `GetAcpToolCallDetail` | unary | one tool call's full bodies, which replay frames omit |
| `GetAcpReplayPage` | unary | a page of the transcript before a given position |

**Capability gates.** The hook-driven methods accept a session by what its agent declares in its
spec's `coding_agent.capabilities`, not by its session-type string: the session type resolves to the
coding agent whose tool file declares it in the host's coding-agent registry
(`CodingAgentRegistry::for_session_type`).
`ReportSessionStatus` and `ReportAgentActivity` need `hooks` (`FAILED_PRECONDITION` otherwise, before the
token is read), `AwaitQuestionAnswer` needs `ask_user_question`, `ReportOperatorNotification` and `RenameOwnSession`
need `operator_notify`. `ActivityServiceImpl::with_agents(registry)` supplies the registry; the daemon passes
its host's coding agents (`DaemonSessionHost::activity_service`), and a service built without one holds
`CodingAgentRegistry::empty()`, which refuses every hook report. Deleting a session removes the
worktree of any agent session (a session type a coding agent declares) and of `workspace` (checked
through `is_no_agent_session_type`), except one whose agent declares
`keep_worktree_on_delete` (`worktree_removal_applies_to`).

**Hook payload mapping** (`hook_request.rs`): `session_status_request` and
`agent_activity_request` map a hook's stdin JSON to the two hook reports. Both accept snake_case
fields and Antigravity's camelCase protojson (`hookEventName`, `conversationId`, `notificationType`,
`toolName`, `toolInput`, plus nested `toolCall: { id, name, args }`, `result`, and top-level `error`).
Every hook path uses the one mapping: the local `tddy-tools session-hook` and a target session's
hook-log follower in `tddy-agent-launch`, which delivers in-process through `HookReportDelivery`.
A target session's hooks are followed from its `.tddy/hooks.log` on the target; a line with the
wrong token, an unknown event or an unparseable payload is dropped and counted, never delivered.
**Orchestrator guard** (`antigravity_guard.rs`): `evaluate_antigravity_orchestrator_guard` decides an Antigravity `PreToolUse` payload for an orchestrator session. It allows `call_mcp_tool` only for `tddy-tools` and `read_file` only under the `tddy-tools` MCP schema cache (with `..` resolved first), and denies every other native tool with a reason. `tddy-tools session-hook --orchestrator-guard` returns its decision. Tests: `tests/antigravity_hooks_activity_acceptance.rs`, `tests/antigravity_orchestrator_guard_acceptance.rs` and `hook_request::tests`.

**Hook decision** (`hook_decision.rs`): `permission_decision_json(answer, permission_suggestions)`
builds Claude Code's `PermissionRequest` decision from an `AwaitQuestionAnswer` response —
`allow_once` → allow, `allow_always` → allow with `updatedPermissions`, `reject_*` → deny with the
message, anything else → `None`. Both hook paths print it: `tddy-tools session-hook
--await-answer` (re-exported as `tddy_tools::session_hook::permission_decision_json`) and a target
session's follower, which writes it into the answer file the hook on the target waits for.
`question_decision_json(answer, tool_input)` (over `encode_question_decision`) builds the
`AskUserQuestion` decision: `PreToolUse` `permissionDecision: "allow"` with `updatedInput` — the
call's own input plus an `answers` map (question text → chosen labels joined with `", "`, then
`other`). `question_decision_json_for(hook_event_name, answer, tool_input)` builds it in the shape
of the hook holding the question: once the waiting `PreToolUse` hold ends unanswered, Claude fires
`PermissionRequest` for the same call, whose waiting hook holds it again as a question — and its
decision is `{"behavior": "allow", "updatedInput": …}`. Mapping that answer as a permission (it
names no `allow_*` option) printed nothing and dropped it. Only an `ANSWERED` wait with answers that fit the call's questions produces one; otherwise
`None`, and Claude shows its own dialog. It moved here from `tddy-tools` (`#target-parity` 6/7) so
the target follower can print it too; the encoding is pinned by `tests/question_decision_unit.rs`.

Proto: [`packages/tddy-service/proto/activity.proto`](../../tddy-service/proto/activity.proto). It
imports `types.proto` for `AgentActivityRecord` and `StreamMode`.

## Families M and N share one service

ACP transcript replay is arguably its own concern, but it is a *view* of agent activity: it shares
`AgentActivityRecord` and `StreamMode`, and three methods do not justify a fourth served coordinate
on the daemon's local socket.

## The delta tick numbering changed here, deliberately

Before this node, a session's first activity delta was numbered **0** — which is also the wire's
"no tick yet" sentinel, so a consumer could not tell *the first delta* from *no delta yet*. Both
LiveKit suites worked around it by warming the room before a client attached.

`StreamAgentActivityDelta` moved to a **new proto** in this node, and carrying a known ambiguity
into a fresh schema makes it permanent. So the rule is now explicit and lives in
[`tddy_service::session_activity`](../../tddy-service/src/session_activity.rs):

```rust
pub const NO_TICK: u64 = 0;
pub const FIRST_TICK: u64 = 1;
const _: () = assert!(FIRST_TICK != NO_TICK);
pub fn next_tick(last: Option<u64>) -> u64;   // None → FIRST_TICK
```

The invariant is a **compile-time** assertion rather than a test, because a constant nobody passes
has no test that would notice it drifting.

It is declared in `tddy-service` rather than here because the producers are this crate and
`tddy-daemon-livekit`'s session room, while the consumer is `tddy-session-sync` — a standalone
shipped binary. Reaching the rule through this crate would put its `livekit` dependency tree into that
binary for three symbols. `tddy-session-sync` migrated in the same PR.

This is a deliberate exception to the stack's "move only" rule, taken because a field-numbering
decision made once, with the single consumer migrated alongside, is cheaper now than at any later
point.

## The ports, and why each is one

`ActivityPorts` is a struct rather than positional parameters: they are all wiring, and the two
`Arc<dyn _>` ports have no type-level distinction at a call site.

| Port | What only a daemon can answer |
|---|---|
| `os_users` | which OS user a session token belongs to — the `users[]` mapping is the daemon's config |
| `tddy_data_dir` | where this host keeps its data; an operator's choice, not a property of this subsystem |
| `activity` | the kernel's `AgentActivity` port over the daemon's one `AgentActivityHub` — the sandbox subsystem publishes into the same hub, so a second one here would leave an in-jail tool call invisible to every stream |
| `conversation_frames` | the kernel's `ConversationFrameFeed` port: the channel the session-agents recorder publishes into, so a conversation's replay tails it |
| `user_dirs` | the daemon's path layout (`UserDirs`): a user's sessions base under `tddy_data_dir` |
| `notifications` | an `Option`, because a host with no subscribers and no stream clients raises no bus, and inventing one here would retain events nobody reads |
| `session_labels` | a session's display name, whose fallback reads `session_list_enrichment` — `ListSessions` is family C and stays in the daemon |
| `usage_bindings` | each coding agent's `usage:` binding by spec id — the host's registry (`HostCodingAgents::usage_bindings`), handed over as data so this crate never learns one agent from another |
| `deltas` | the ring is filled by the session room's poll loop in `tddy-daemon-livekit`, and a patch is a measurement of a live checkout only that host ever took |

`SessionDeltaStores::delta_for_call` returns a `DeltaLookup` with four settled answers a client acts
on — and its `Err` is not a fifth absence, but "this host could not answer the question", which a
client retries.

## Holding a hook for an orchestrator's answer

`AwaitQuestionAnswer` is the one call this service holds open. What it needs reaches
`ActivityServiceImpl` through the builder `with_question_answers(AnswerWaitPorts { pending, presence,
wait })`, not `ActivityPorts`; `ActivityServiceImpl::new` alone wires `AnswerWaitPorts::default()`,
whose `NoOrchestratorIsActive` presence answers every hook `NO_ORCHESTRATOR`. The daemon
(`tddy-session-lifecycle`, `DaemonSessionHost::activity_service`) wires its one `PendingAnswers` and `ServedTerminalPresence` over its terminal store. How long a hook is held is per session (`answer_wait.rs`, `#agent-tools` 19/19): `session_answer_wait(session_dir, session_type, agents)` is the wait the session's start recorded (`record_answer_wait`, file `answer-wait-ms` beside `.session.yaml` — the value written into the agent's hooks file), else its agent spec's `coding_agent.answer_wait_secs`, else `DEFAULT_ANSWER_WAIT_SECS` (120). `AnswerWaitPorts` has no wait field; there is no daemon-wide value. The record is a file rather than a `SessionMetadata` field because `.session.yaml` is `deny_unknown_fields`.

**Presence across hosts.** `OrchestratorPresence::is_active(session_id, orchestrator_daemon_instance_id:
Option<&str>)`: `None` is this daemon. For `Some(peer)`, `ServedTerminalPresence` calls
`DaemonSessionHost::peer_serves_main_terminal`, which classifies the id against the eligible-daemon
roster (`classify_addressed_daemon_route`) and asks the peer `IsSessionTerminalServed` through
`common_room_slot(..).forward_to_peer_within(.., PEER_PRESENCE_TIMEOUT)` — 3 s, shorter than the
general forward deadline. Absent on any doubt: off-roster, no common room, a forward error, the
deadline or an undecodable answer all mean `false`, logged at `warn` (the operator's answer to "why did
this child not wait?"). The peer is asked once per hook, before the waiter opens; a peer that dies
after answering "served" costs the hook its session's answer wait, never more.

**The transport gate.** `IsSessionTerminalServed` carries no token, so `RequestTransport::LiveKit` is
its only gate. The transport is set by the listener (`tddy-livekit` builds its `ServerEngine` with
`RequestTransport::LiveKit`), not read from the request, so a Unix-socket, pipe, HTTP or in-process
caller cannot claim it. Any participant a LiveKit room admits can ask, not only peer daemons; what
it learns is one boolean about a session id it already knows.

- **`pending_answers::PendingAnswers`** — the waiters, one per `request_id`, in memory. It implements
  `#coagents`' `PermissionAnswering` (`answer_as` delegates to `answer_with_message` with no
  message; `deferred_to_user` is always false; `pending_request` is the earliest-opened open
  request). The first answer wins; answered ids are remembered for the last
  `ANSWERED_REQUESTS_KEPT` (1024) answers so a second is refused naming the first answerer. An answer
  given before its hook waits is that wait's outcome; a wait that times out closes its request, and
  an answer that lands between the deadline and the lock is returned, not lost. A wait replaced by a
  re-open of the same id never closes the new waiter.
- **`answers::answer_permission`** — what `AnswerSessionPermission` runs on the child's host: the
  orchestrator check (`require_orchestrator`), already answered, the pending question and its kind,
  the waiter and its offered option, then delivery, an activity row and clearing the question —
  through `clear_answered_pending_question`, only if it is still the answered `request_id` (the hook
  has returned, so Claude may have recorded its next one; `#home-inbox` 11/11).
  `permission_request_view` turns `#home-inbox` 3/8's `PendingQuestion` into the
  `PermissionRequestView` an orchestrator reads; `AnswerRefusal` carries every refusal's text.
- **`pending_answers::question`** — the waiters of `AskUserQuestion` calls, `PendingAnswers`' question
  methods (`open_question`, `wait_for_question`, `answer_question_with`, `question_answered_by`) over a
  `QuestionSlots` behind their own lock, beside the permission waiters: a permission is answered with
  one option id, a question with an answer per question, and `PermissionAnswer` has no room for that.
  Same rules otherwise (one waiter per `request_id`, first answer wins, the same
  `ANSWERED_REQUESTS_KEPT` memory). The waiter holds the question **as recorded when the hook opened
  it**.
- **`answers::answer_question`** — what `AnswerSessionQuestion` runs: `answer_permission`'s first
  three checks (orchestrator, already answered, a pending question open under the `request_id` — and
  one that carries a `request_id`, else `NoRequestId`), then the kind (`NotAQuestion` for a
  permission), the waiter, and `validate_question_answers` against the **waiter's** question, not the
  file's, so the answers are checked against what the hook is really holding. Delivery, the
  `question:<request_id>` activity row, and clearing the pending question — only if it is still that
  question, the same `clear_answered_pending_question` — follow. `AwaitQuestionAnswer` branches on the pending question's kind: `permission` as
  before, anything else is a question and `ANSWERED` carries `answers`.
- **`orchestrator_presence::OrchestratorPresence`** — the port: whether this daemon serves a
  session's main terminal.

## Following a conversation rotation (`#orchestrators` 6/11)

`ReportSessionStatus` carries `hook_event_name`, `agent_conversation_id` and `hook_fields` (every
top-level string field of the hook event) on every report. After the status is written,
`follow_conversation_rotation` (`service/conversation_rotation.rs`) handles the session's agent
spec's `coding_agent.conversation`:

- **`ConversationSlot::HookReported { hook, id_field }`**: when `hook_event_name == hook` and
  `hook_fields[id_field]` is non-empty, `follow_hook_reported_conversation` /
  `record_hook_reported_conversation` records the reported id into `.session.yaml`
  `agent_conversations` (`Start` when empty, `Rotate` for any distinct later id; duplicate ids are
  ignored by `record_agent_conversation`).
- **`ConversationSlot::DaemonSessionId { rotation }`**: runs the report through `RotationSlot::step`
  and, on `RotateTo`, appends the new conversation to `.session.yaml` `agent_conversations`
  (seeding a list-less session with its own id). The "current" conversation is the newest entry, or
  the session id.

The state between the `ends` and `begins` reports is the marker
`<session dir>/.conversation-rotation-armed`, not service state: callers build an
`ActivityServiceImpl` per request, and `.session.yaml` is `deny_unknown_fields`. It lives in the
session directory, never the worktree, so worktree sync never carries it, and session deletion
removes it with the directory. A marker a crash left behind is cleared by `Disarm` on the next report
that cannot complete the rotation.

## Following the reported model

After `follow_conversation_rotation`, `ReportSessionStatus` runs `follow_reported_model`
(`service/model_report.rs`): the report goes through the session's agent spec's
`coding_agent.model_report` sources
([coding-agent-specs.md § Model report](../../tddy-coding-agent-specs/docs/coding-agent-specs.md#model-report-coding_agentmodel_report)),
and a model they yield that differs from `.session.yaml` `model` replaces it. Every resume path
renders `--model` from that field, so a model the operator picked inside the agent (`/model`)
survives a resume; the resume code reads the record and knows nothing of the report.

- **`reported_model`** tries the sources in order, each only on the events it names
  (`ModelReportSource::applies_to`); the first whose value `ModelReportSource::accepts` wins. A
  `hook_field` source reads `req.hook_fields`. A `usage` source evaluates the session's usage
  binding (`ActivityPorts::usage_bindings`, `tddy_usage::account`) over its current main
  conversation — the last of `agent_conversations`, else the `usage-context.json` one — in
  `spawn_blocking`, with an empty `fallback_model`: a transcript naming no model yields none rather
  than the start's model. A failed read logs a warning and yields none.
- **Re-read before writing.** `record_model` reads `.session.yaml` again after the transcript
  read's await and writes only the `model` field onto that copy, so a status or rotation another
  report wrote meanwhile is kept. An unchanged model writes nothing.
- An agent without the slot, or a session type no coding agent declares, records nothing.

Tests: `tests/model_report_record.rs` — a Cursor session recording its hooks' model and what `auto`
reports itself as, a report naming no model leaving the record alone, a tool call on another model not
re-pointing a Cursor session, a Claude session recording its `SessionStart` model and a mid-session
pick from its transcript, a `<synthetic>` message being no model, and a prompt reading no transcript.

## What is deliberately not here

`daemon_instance_id` routing, for the reason node 6's `tddy-session-files` gives: forwarding a call
to the peer holding the transcript needs the common-room slot, the eligible-daemon roster and the
LiveKit forwarding clients. `tddy-daemon`'s `PeerRoutedActivity`
([`connection_service/svc_activity_ports.rs`](../../tddy-daemon/src/connection_service/svc_activity_ports.rs))
wraps this implementation and holds that fork — and with it the two streaming methods' "forwarding
is not supported yet" refusal, which is a statement about the transport's idle deadline rather than
about activity.

## The four relays

[`streams.rs`](../src/streams.rs) holds the live relays the four streaming methods hand back. Each
reads an `AgentActivityHub` or notification-bus receiver and writes frames into an mpsc channel
until the client hangs up, so the **relay**, not the handler, owns a subscription's whole life. None
of them touches a peer, a room or a config, which is why all four could move.

`relay_session_notifications` delivers only on a **positive** owner match: the bus is host-wide, so
that check is the only thing between one operator and another's sessions, and a notification whose
owner is empty reaches nobody.

## The second server

`tddy-coder`'s session participant serves families M and N too, for LiveKit-routed sessions, at the
same `activity.ActivityService` coordinate
([`packages/tddy-coder/src/session_participant/activity_service.rs`](../../tddy-coder/src/session_participant/activity_service.rs)).
It moved in lockstep in the same PR, for the reason
[`packages/tddy-coder/docs/changesets/2026-08-02-activities-tail-first-autoscroll.md`](../../tddy-coder/docs/changesets/2026-08-02-activities-tail-first-autoscroll.md)
records: when the two hosts drift, the same session opens tail-first over HTTP and head-first over
LiveKit.

Unlike node 6's terminal family — where the participant registers `tddy-terminal-rpc`'s own entry
constructor, so there is one implementation — the participant here keeps **its own** replay
handlers. Both read the shared `acp_replay` helpers of `tddy-service-replay`, but the framing around them is
written twice. See
[`docs/dev/todo/2026-09-12-the-acp-replay-framing-is-written-twice.md`](../../../docs/dev/todo/2026-09-12-the-acp-replay-framing-is-written-twice.md).

## Module layout

| Module | Production lines | Holds |
|---|---:|---|
| `service.rs` | 246 | `ActivityServiceImpl`, the session-directory and hook-session resolution every method shares, `publish_for_session`, `activity_delta_frames` and the two stream adapters (`streamed`, `relayed`) |
| `service/ports.rs` | 158 | the ports the daemon injects: `ActivityPorts`, `SessionLabels`, `SessionDeltaStores` and `NoSessionDeltaStores`, `DeltaLookup`, `DeltaScope`, `MeasuredDelta` — re-exported from `service` |
| `service/rpc.rs` | 404 | the `activity.ActivityService` trait impl: the five streams, the two ACP replay reads, and the two hook reports as one-line delegations |
| `service/usage_pollers.rs` | 159 | `UsagePollers`: the per-session poller registry, the poll loop, the subscriber relay that leaves on a dropped stream, and the `ConversationRecord` → `UsageConversation` mapping |
| `service/question_answers.rs` | 167 | `AnswerWaitPorts` and `await_question_answer_impl`, the long-held hook call |
| `answers.rs` | 434 | `answer_permission`, `clear_answered_pending_question`, its refusals and `permission_request_view` |
| `pending_answers.rs` | 249 | `PendingAnswers`, the in-memory waiters |
| `orchestrator_presence.rs` | 32 | the `OrchestratorPresence` port and `NoOrchestratorIsActive` |
| `path_grants.rs` | 76 | `PathGrantStore`, `PathGrant`, `PathGrantMode`: an orchestrator session's operator-granted paths, persisted as `<session_dir>/path-grants.json` (read by the daemon's read reach — [project concept § Read reach](../../../docs/ft/daemon/project-concept.md#read-reach)) |
| `path_access.rs` | 225 | `PathAccessRequests`: an orchestrator's `RequestPathAccess` requests held in memory for the operator — record, list, answer (Allow writes a `PathGrant` per path), withdraw, and a bounded wait (`PATH_ACCESS_WAIT`, 10 min) that times out as unanswered; `mode_name` and `PendingPathAccess::into_proto` for the wire ([project concept § Access requests](../../../docs/ft/daemon/project-concept.md#access-requests)) |
| `service/hook_reports.rs` | 215 | the two hook reports' bodies, `report_session_status_impl` and `report_agent_activity_impl`, as inherent methods: a trait impl cannot be split across files and `restructure`'s `extract_method` is refused inside an `#[async_trait]` impl, so the trait methods delegate here |
| `service/model_report.rs` | 123 | `follow_reported_model`, `reported_model` and `record_model`: the session record following the model its agent reports (`coding_agent.model_report`) |
| `service/transcript_messages.rs` | 54 | `record_spoken_message`: a status report's `prompt` (`UserPromptSubmit`) and `last_assistant_message` (`Stop`) appended to `acp-transcript.jsonl` as user and agent message frames, for the session's own conversation only |

Production lines are counted to the first `#[cfg(test)]`; the budget is 500.

## Known gaps

- ⚠ **This crate barely tests itself** — no `tests/` directory, and the only `#[cfg(test)]` module
  are `path_grants.rs`'s three store tests and `path_access.rs`'s six request tests. Every assertion about the subsystem is made from `tddy-daemon`'s suites.
  See [`docs/dev/todo/2026-09-12-tddy-session-activity-has-no-tests-of-its-own.md`](../../../docs/dev/todo/2026-09-12-tddy-session-activity-has-no-tests-of-its-own.md).
- ⚠ **Nothing checks that the moved ACP replay output matches what the old coordinate produced.**
  For a move-only change that is the key check, and it is absent. Same entry as above.
- `report_agent_activity_impl` (`service/hook_reports.rs`) is 129 lines, over the 60-line function
  threshold, with no code-issue record yet: the `PreToolUse` and `PostToolUse` record builders are its
  seam.

## Related

- [session-notifications.md](./session-notifications.md) — the bus, its subscribers and their interest filters
- [docs/ft/daemon/session-notifications.md](../../../docs/ft/daemon/session-notifications.md) — the feature
- [docs/ft/web/agent-activity-pane.md](../../../docs/ft/web/agent-activity-pane.md) — the browser's reader
- [docs/ft/coder/acp-replay-lazy-tool-bodies.md](../../../docs/ft/coder/acp-replay-lazy-tool-bodies.md) — why replay frames omit bodies
- [docs/ft/daemon/session-worktree-sync.md](../../../docs/ft/daemon/session-worktree-sync.md) — what the delta ticks are for
- [connection-service.md](../../tddy-daemon/docs/connection-service.md) — the 33 methods that stayed
