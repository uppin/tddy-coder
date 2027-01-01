# The live agent roster and the subagent conversation runtime

## Purpose

Two public modules serve everything a session does with its specialized agents. **`roster`** is the
in-jail registry that follows the session's live agent roster over `StreamSessionAgents`: which
agent a call may address, which exec tools an attached agent has taken over, and the conversation
RPCs that reach an agent this process holds no def for. All of those are addressed at
`session_agents.SessionAgentService` — the coordinate `#unbundle` node 7 moved family B to, served
by `tddy-session-agents` in front of the runtime here — read from
`tddy_service::session_agents::SESSION_AGENT_SERVICE` so this client and that server cannot disagree
about the name. **`subagent_runtime`** is the table of open conversations, the turns running on
them, and what each has spent.

This crate owns them because it already owns every type they manipulate — `subagent`'s session
traits, `agent_def::SpecializedAgentDef`, `openai::TokenUsage` — plus the two dependencies neither
`tddy-core` nor `tddy-service` can carry: `tddy-service`'s `session_agents.proto` types (which
`tddy-service` is *below*, so it cannot hold `registry`). How a jail reaches its facilitating daemon is
the `FacilitatingDaemon` port of `tddy-session-tool-client`'s `:api`, which the program installs.

Since #flat-ports 6/16 the **vocabulary** — the agent and harness-profile definitions with the
parsing of text already read, the OpenAI chat wire types, the permission / turn / yield / result /
replacement / tool-argument values, `StopReason`, `PromptOutcome`, `SubagentError`,
`CodebaseAccess`, `WarmupOptions`, `normalize_replaced_tools`, and the `SubagentSession`,
`TurnCancelling` and `PermissionAnswering` traits — lives in the crate's interface
(`tddy_discovery_api`, built from `api/`), re-exported here as `api` and again at every old
module path. What runs — the turn loops, the OpenAI HTTP client, the codebase scanning, the
roster and its registry, the warm-up probes and the provider queue — stays in this
implementation; a caller that only names and reads those values depends on the interface alone.
The roster **seed codec** lives in the library part `tddy-discovery-roster-seed` beside this
crate, generic over `prost::Message` (a library may not depend on an interface, and the roster
messages live in `tddy-service-interface`); `roster::roster_seed` keeps the
`SessionAgentRoster` spelling of it and the wrapper that reads the environment.

A host that runs a model agent without naming the turn loop opens it through the interface's
`ModelLoops` port, with the conversation in one `ModelLoop` value; `subagent::SpecializedModelLoops`
is the implementation, each conversation a `SpecializedSubagentSession` of its own.

`agent_def::load_agent_defs_on` classifies each `<tddyhome>/agents/*.yaml` through
`read_agent_def_document` → `AgentDefDocument` (a definition, a harness profile, or malformed); a
profile — any document with a top-level `harness:` key, `harness_profile::names_a_harness` — is
skipped with a debug log, never a parse warning, and loaded by `harness_profile::load_harness_profiles_on`
instead (`HarnessProfile { name, label, harness, provider_account, model }`, `deny_unknown_fields`, so a
`base_url` or `api_key` beside it is refused; `parse_harness_profile`, `harness_profile_rows`). See
[Harness profiles](../../../docs/ft/daemon/harness-profiles.md).

## What is here and what is not

| Here | In `tddy-tools` |
|---|---|
| `LiveAgentRoster` and its four-state currency, the seed, the subscription and its backoff | the `subagent_*` MCP tool bodies, their input schemas, and the `ToolRouter` they are advertised through |
| the conversation table, `PendingTurns`, token accounting, the status report to the facilitating daemon | `subagent_new_session_schema`'s roster-derived `enum` and the JSON shapes the tools answer in |

The line is the one every seam in `#unbundle` node 5 was drawn on: **the shape of an MCP tool
belongs to the crate that speaks MCP**, and the logic behind it belongs to the crate that owns the
types. `tddy-tools` reaches this module as `tddy_tools::session_agents`, the path it was reached by
before it moved.

## Where the design is written down

The module docs carry it, and they are the authority rather than a summary of one:

| Module | What it is answerable for |
|---|---|
| `roster` (`src/roster.rs`) | the two properties the registry exists to hold — a frame *replaces* rather than merges, and a registry that cannot be kept current *refuses* — and the bound on the second: a withdrawal never outlives the reachability of its replacement |
| `roster::registry` | what the roster currently says and what it permits |
| `roster::seed` | what the spawn environment claimed, deliberately the weakest input |
| `roster::stream` | whether to subscribe at all, and one subscription reconnected forever |
| `roster::conversation` | running an agent this process holds no def for, by asking the facilitating daemon to run it |
| `roster::link` | the slot for the `FacilitatingDaemon` port: `install_facilitating_daemon` (once, first wins). With none installed there is no transport, the log names the missing call, and a connection is refused |
| `subagent::turn_request` | what a caller may ask of a turn — a new question, a continuation, a rewind, a correction — and the budget it runs under, including why the **floor** is as load-bearing as the ceiling |
| `subagent::transcript` | one conversation's addressable history: id minting that never reuses a discarded id, preview truncation, and rewind boundary-snapping that never separates a tool call from its results |
| `subagent::turn_start` | what a turn does before its first model call, in the order that is its contract: clear the repeat ledger when the caller brings something new, rewind (worktree reset first), take in the caller's files, then append the turn's messages with the sync notice last |
| `subagent::worktree_sync` | the `WorktreeSyncPort` a turn asks to merge the caller's current files into the conversation's worktree, its `SyncAnswer`, and the texts the model and the caller read — `sync_notice` and `sync_refusal` |
| `subagent::worktree_reset` | the `WorktreeResetPort` a rewind asks to take the conversation's worktree back, and the `ResetTarget` / `WorktreeReset` it speaks in (re-exported from `tddy-subagent-worktree`) — the discovery crate owns no git |
| `subagent::result_summary` | the bounded, structured facts of one tool result — per-tool extraction from the result JSON at the transcript's append site, serialized as one externally tagged object (`{"read": {…}}`) |
| `subagent::grep_context` | the `before`/`after` window a `GREP` asks for — argument reading that rejects past the ceiling rather than clamps, the shared context-entry shape, and the Local path's window computation over the file's own lines |
| `subagent::yield_condition` | the per-turn conditions that yield a turn back to its caller — predicate types, evaluation against a call's arguments and result summary, and the validation that refuses a condition before the turn runs |
| `subagent::replacement` | the caller's replacement call and result on a resume — validation (tool set derived from the advertised definitions, the tool's own argument schema, a bounded JSON result), and the transcript append that records both with minted ids and dispatches nothing |
| `subagent_runtime` | a conversation outlives the `tools/call` that opened it; a turn outlives the call that started it |

## One entry point per turn, and one rule the loop will not break

`SubagentSession` has a single turn method, `take_turn(TurnRequest)`. The request is built from one
of two starting points so the intents cannot be confused — `TurnRequest::prompting` asks something
new, `TurnRequest::resuming` carries on what is already there — and the builders narrow it from
there (`from_message`, `with_correction`, `within_turns`). Both implementors take it: the in-process
`SpecializedSubagentSession` and the `RemoteAgentSession` that asks the facilitating daemon to run
the loop.

Two rules the runtime holds regardless of implementor:

- **A budget spent entirely on tool calls of which none ran is an error, returned before any model
  call.** The synthesis turn asks a model to summarise "citing the specific file:line locations you
  found" and has nothing that checks anything was found; at `temperature: 0.0` a model obliges
  deterministically. The guarantee is that nothing was asked to summarise, not that its answer was
  discarded. The conversation is left exactly as the failed call built it and stays promptable and
  rewindable. **The guard sits on the budget-exhaustion path alone** — a model that ends the turn
  early after every tool call failed still returns its answer
  ([`docs/dev/todo/2026-09-26-the-honest-failure-guard-does-not-cover-a-model-ended-turn.md`](../../../docs/dev/todo/2026-09-26-the-honest-failure-guard-does-not-cover-a-model-ended-turn.md)).
- **A caller's budget is bounded; a definition's is not.** `1..=50`, clamped to the nearer bound and
  the clamp reported in `PromptOutcome::clamped_max_turns`. A definition's own figure is the
  operator's configuration and stands as written. The floor exists because the loop runs
  `0..turns`: a zero budget runs no turn, so no tool call can fail, so the outage guard has nothing
  to fire on and control reaches the synthesis turn with a history holding only the prompt.

`RemoteAgentSession` refuses one shape the local session accepts: a turn carrying **both** a new
prompt and a rewind point or correction. No MCP caller can construct it, so no wire field was
invented for it.

**`RosterCurrency` is private, and that is a decision.** It has four states — `Seeded`,
`Current`, `Stale`, `Unreachable` — and only some of them may still enforce a tool withdrawal.
Callers read the *answers* instead: `RosterStatusReport::{applied_rev, refusal}` and the refusals
from `resolve` and `check_tool_available`. Publishing an internal state machine would make those
four states contract.

## What a mutating call did to the conversation's worktree

With Managed access the daemon runs a conversation's calls in that conversation's own worktree
([`tddy-subagent-worktree`](../../tddy-subagent-worktree/README.md)) and answers a mutating call with
the tool's own fields plus `worktreeChange` — files created, updated and removed, lines added and
removed, and the short hash of the commit that recorded it (absent when the call changed nothing).
`subagent::worktree_change` lifts it from the still-structured result at the transcript append site
onto `MessageDescriptor::worktree_change`, which `prompt_outcome_json` serializes as `worktreeChange`
beside `resultSummary`. It is a sibling of the summary rather than a field of it: it describes the
worktree, not the tool's answer, and `SHELL` and `AWAIT` change files their own summaries never
mention. A read, or a call outside a conversation worktree, carries none. The object is bounded — no
paths — because it rides every mutating result of a turn.

## A rewind takes the worktree back

`subagent_resume { fromMessageId }` takes the conversation's files back with its transcript. With a
`WorktreeResetPort` configured (`SubagentConfig::{worktree_reset, with_worktree_reset}`, handed to the
session by `SpecializedSubagentSession::resetting_worktree_through`), the turn start (`subagent::turn_start`,
called by `take_turn` after validation) does this before the cut:

1. if the request rewinds and `TurnRequest::resets_worktree()` (the default; `keeping_worktree()` opts
   out), `Transcript::commit_kept_by(point)` picks the target — the commit recorded on the last kept
   entry's `worktree_change`, or `ResetTarget::Base` when none kept a commit. It shares
   `last_kept_by` with `rewind_to`, so the reset and the cut cannot disagree about which entries a
   rewind keeps;
2. `port.reset(target)` runs. `Ok(None)` means the conversation has no worktree; an `Err` fails
   the turn **before `rewind_to`**, so a failed reset leaves the transcript, and the refusal, as
   they were. The reset precedes the cut for exactly that reason;
3. the transcript is cut; the caller sync (below) and the first model request therefore follow the
   reset;
4. `PromptOutcome::worktree_reset` carries the `WorktreeReset` (absent for no port, an opt-out, no
   rewind, or no worktree), and `prompt_outcome_json` serializes it as `worktreeReset { to,
   droppedCommits }`.

`TurnStep::FinalAnswer` boxes its `PromptOutcome`, which grew past clippy's variant-size limit. The
port is a trait rather than a dispatch-closure tool name because a reset is not something the model
can call. The host-side implementation lives in `tddy-tools`; the tests inject a recording port and
assert both the target asked for and that no model request had been made when it was asked.

## Every turn takes in the caller's current files

A caller that took part of a subagent's work, edited files itself, and prompts or resumes the
conversation would otherwise send the subagent back into a tree the caller no longer has. With a
`WorktreeSyncPort` configured (`SubagentConfig::{worktree_sync, with_worktree_sync}`, handed to the
session by `SpecializedSubagentSession::syncing_worktree_through`), every turn asks the host that owns
the worktree to merge the caller's files in
([`tddy-subagent-worktree`](../../tddy-subagent-worktree/docs/conversation-worktree.md) § Caller
sync). The discovery crate owns no git: the port answers a `SyncAnswer` —
`Merged(WorktreeSync)`, `Nothing` (no worktree yet, or nothing new from the caller), or
`Conflicted { paths, more_paths }`.

`SpecializedSubagentSession::prepare_turn` (`subagent/turn_start.rs`) runs the turn's start in this
order, and the order is the contract:

1. **Repeat ledger.** A new prompt, a correction, a rewind point or a replacement clears the
   repeated-call ledger (`RepeatedCalls::forget_earlier_calls`).
2. **Reset**, when the request rewinds and resets the worktree (above) — before the cut, so a failed
   reset leaves the history whole.
3. **Rewind** — `Transcript::rewind_to`.
4. **Sync**, when `TurnRequest::syncs_worktree()` (the default; `without_sync()` opts out — the
   `syncWorktree: false` of both MCP tools) and a port is present
   (`worktree_sync::take_in_callers_files`). After the reset, so the caller's files merge into the
   worktree the turn will run on; before anything is appended, so a conflict refuses the turn before
   a single model call. `Merged` **clears the repeat ledger again**: a read it remembers can now return
   different content, so the subagent may read a file again without being refused as a repeat.
   `Conflicted` fails the turn with `sync_refusal`; a port error fails it the same way.
5. **Appends** (`append_turn_messages`): prompt, correction, replacement — then the **sync notice
   last**, so it follows a replacement's completed tool-call group and is what the model reads right
   before it acts.

`sync_notice(&WorktreeSync)` is one user message:

> The caller changed 3 files since your last turn (+41 −7): README.md, src/lib.rs, src/new.rs. Your
> worktree now has their versions — re-read before relying on what you read earlier.

`sync_refusal(paths, more_paths, rewind)` names the conflicted paths and the three ways forward —
pull those commits first (`subagent_pull`), change the files, or carry on without the caller's changes
(`syncWorktree: false`). Both name at most `SYNC_NOTICE_PATHS` (20) paths, then `and N more` (counting
what the host already left out); a path holding a control character is Debug-quoted, so a newline in a
file name cannot forge a line of the message. A refusal after a rewind does not undo it: `RewindApplied`
makes the refusal say the conversation stays rewound, and its worktree reset when one ran.

`PromptOutcome::worktree_sync` carries what was merged (absent for no port, an opt-out, or nothing
merged), and `prompt_outcome_json` serializes it as `worktreeSync { commit, files, lines, paths,
morePaths }`. The host-side port (`ConversationWorktreeSyncPort`) lives in `tddy-tools`. The tests
(`tests/caller_sync_acceptance.rs`) give the reset and sync ports one shared event log, each event
noting the model requests seen, so the order reset → sync → first model call is asserted directly.

## A coding subagent's turn can pause on a permission request

`StopReason::PermissionRequested` ends a turn whose coding agent asked permission; the outcome's
`permission_request` (`subagent/permission.rs`, `PermissionRequestView`) names it, and a
`TurnRequest::with_permission_answer` on the next turn answers it. The parking itself lives in
`tddy-coding-subagent` (`ParkedPermissions`); this crate owns the types, the outcome JSON's
`permissionRequest`, the conversation link's frame parse and answer encode, and the model loop's
refusal of an answer (it never asks). Product rules:
[managed-codebase subagents](../../../docs/ft/coder/managed-codebase-subagents.md#a-coding-subagents-permission-request-is-the-callers-to-answer).

A caller may instead hand the request to the user: `TurnRequest::deferring_permission_to_user`
(encoded on the link as `defer_permission_to_user`) holds the turn until either side answers, and
`PendingTurns::mark_awaiting_user` makes the pending JSON say `awaitingUser`. `subagent/permission.rs`
also owns the second resolver: `PermissionAnswering` (`answer_as`, `answered_by`,
`deferred_to_user`, `pending_request`) and `AnsweredBy { MainAgent, User(login) }`, plus the
`permission:<requestId>` transcript id and the answered record's output shape. A session exposes its
handle through `SubagentSession::permission_answerer` (default `None`). In `subagent_runtime::run_turn`
a permission answer to a remote conversation whose session a deferred turn holds is sent to the
daemon without waiting on that lock (`RemoteConversationHandle::take_turn`).

`SubagentSession::turn_canceller` (default `None`) hands out a `TurnCancelling` handle
(`cancel_turn`) for a session that can cancel its running turn and stay open — a coding agent's
`session/cancel`. On the link, `AgentConversationLink::cancel(conversation_id, keep_conversation)`
returns the daemon's `conversation_kept`; `RemoteConversationHandle::cancel` closes (`false`) and
`cancel_turn` asks to keep the conversation (`true`). Product rules:
[agent activity pane § The user answers a deferred permission request](../../../docs/ft/web/agent-activity-pane.md#the-user-answers-a-deferred-permission-request-added-2026-10-25).

## Features

`livekit` is **off by default** and forwards to `tddy-session-tool-client`'s. A jail that reaches its
daemon over the in-jail socket links no LiveKit SDK to follow a roster; `tddy-tools`' own default-on
feature turns it on.

## Testing

The heaviest coverage is not in this crate and deliberately stays where it is: `tddy-tools`'
`session_agent_roster_client_acceptance` (48), `session_agent_conversation_client_acceptance` (13),
`subagent_status_wait_acceptance` (14), `subagent_tool_advertisement_acceptance` (8) and
`subagent_async_response_acceptance` (13) drive the real `--mcp` stdio wire with `assert_cmd`, so
they prove the runtime works *wherever* it is implemented. Rebuilding them around a library call
would have thrown that property away. The unit tests that exercise the conversation table moved with
it.

The turn-control behaviour is covered **here**, against a `wiremock` provider, because the strongest
assertion available is *the request body the model receives*: that no synthesis request was sent (an
exact request count, never a content check — a presence check would pass if synthesis ran and
happened to fail), that a rewind truncated the history to the right prefix (compared element-wise,
never by length), that a correction is one message in final position, and that a clamped budget
produced exactly *N* requests. `subagent_tool_outage_red.rs`, `subagent_message_ids_red.rs`,
`subagent_resume_red.rs` and `subagent_turn_budget_red.rs` are those suites;
`subagent_context_exhaustion_red.rs` established the pattern.

Several of them assert an **absence** — no synthesis request, no extra message. Those assertions
have no positive control that would fail if the harness stopped driving the code at all; recorded
in
[`docs/dev/todo/2026-09-26-five-absence-assertions-in-the-new-subagent-suites-have-no-positive-control.md`](../../../docs/dev/todo/2026-09-26-five-absence-assertions-in-the-new-subagent-suites-have-no-positive-control.md).

## Related

- [Session agent roster](../../../docs/ft/daemon/session-agent-roster.md) — the product contract, § Invoking an agent and § The roster stream
- [Sandboxed codebase mode](../../../docs/ft/coder/sandboxed-codebase-mode.md) — the jail this runs inside
- [`tddy-session-tool-client`](../../tddy-session-tool-client/README.md) — the transport underneath
- [`tddy-tools`](../../tddy-tools/README.md) — the MCP surface that drives both modules
