# Managed-Codebase Mode + Discovery Subagents (ACP-shaped MCP)

## Summary

Formalizes today's "remote codebase" concept as a named session mode — **managed codebase** —
and adds the ability to wire **specialized subagents** into that mode. A subagent is a
conversational helper (starting with the existing FastContext discovery agent,
[discovery-agent.md](discovery-agent.md)) that the main coding agent (Claude Code) can open a
**conversation thread** to, over MCP, and ping-pong codebase questions against — instead of doing
every exploration step itself.

Managed-codebase mode is the *existing* behavior, renamed for users: the real codebase lives on a
daemon/host the agent cannot touch directly; every file/shell operation is proxied through
`mcp__tddy-tools__*` tools (see [remote-codebase-mode.md](../daemon/remote-codebase-mode.md)). This
feature does not change that proxying — it adds a second, independent MCP surface on the same
`tddy-tools --mcp` server: a small set of **subagent tools** shaped after **ACP**
(Agent Client Protocol) terminology, so opening/continuing a subagent conversation feels like the
same `session/new` → `session/prompt` shape the codebase already uses for `ClaudeAcpBackend` /
`CodexAcpBackend` ([codex-acp-backend.md](codex-acp-backend.md)).

A subagent can also be a **coding agent** — Claude Code, Codex or OpenCode over ACP, launched by the
daemon as the session's user on the session's worktree. The same `subagent_*` tools reach it; in a
managed session it is managed too (native tools withdrawn, `tddy-tools --mcp` its only tool server).
Its command, MCP servers and withdrawal render from the agent's tool definition (`#agent-tools 11/12`).
See [Session agent roster § Coding agents](../daemon/session-agent-roster.md#coding-agents).

## ACP → MCP tool mapping

| ACP concept (`agent-client-protocol` crate)      | MCP tool on `tddy-tools --mcp`                                     |
|---------------------------------------------------|----------------------------------------------------------------------|
| `session/new` (`NewSessionRequest`)               | `subagent_new_session` — input `{ agent?, sessionId?, cwd? }` → `{ sessionId }` |
| Client-chosen `SessionId`                         | `sessionId` input — the **main agent** decides the conversation id; a fresh id is generated only when omitted |
| `session/prompt` (`PromptRequest`)                | `subagent_prompt` — input `{ sessionId, prompt: [ContentBlock], graceMs?, maxTurns?, syncWorktree? }` → the turn's outcome, or `{ responseId, pending: true }` once `graceMs` elapses |
| *(no ACP counterpart)*                            | `subagent_resume` — input `{ sessionId, fromMessageId?, correction?, replacement?, permission?, deferPermissionToUser?, resetWorktree?, syncWorktree?, maxTurns?, graceMs? }` → the same outcome shape, for a turn that resumes a yielded conversation with the caller's replacement call and result |
| *(no ACP counterpart)*                            | `subagent_await` — input `{ responseId, timeoutMs? }` → the same outcome, or `{ responseId, pending: true }` again |
| `PromptResponse.stopReason`                       | output field `stopReason`: `"end_turn"` \| `"max_turn_requests"` \| `"cancelled"` \| `"context_exhausted"` |
| Response `content` (`ContentBlock[]`)             | output field `content`: `[{ "type": "text", "text": "..." }]` |
| *(no ACP counterpart)*                            | output field `messages` — the messages **this turn appended**, each `{ id, role, tool, toolCalls, isError, preview, resultSummary }`; plus `clampedMaxTurns` when the ceiling cut the budget |
| `session/cancel`                                  | `subagent_cancel` — input `{ sessionId }` |

These tools use plain JSON (serde), not the `agent-client-protocol` crate — that crate's
`Client`/`Agent` JSON-RPC machinery drives a *subprocess*; here the "subagent" runs as an in-process
loop inside `tddy-tools`, exposed as ordinary MCP tools. Only the vocabulary (`sessionId`,
`stopReason`, `end_turn`, `ContentBlock`) is mirrored, so a reader familiar with ACP recognizes the
shape immediately.

"Yield when there's an opportunity for an extra prompt" (the requirement that the subagent's
internal tool-call ↔ tool-result loop hands control back to the main agent) = the loop terminating
on a `<final_answer>` (→ `stopReason: "end_turn"`), on hitting the turn budget in force for the call
(→ `stopReason: "max_turn_requests"`), or on a model that refuses the turn because its context
window is full (→ `stopReason: "context_exhausted"`, whose outcome carries a handoff brief for a
fresh conversation — that condition is not one the same conversation recovers from, because every
further turn re-sends the same oversized history). Exposed per-turn rather than only at the very end
of a whole invocation.

The one way a turn ends without a `stopReason` is **[a total tool outage](#a-turn-in-which-no-tool-call-succeeded-is-an-error)**,
which is an error result rather than a landing.

## Architecture

```
Claude Code (main agent, managed-codebase mode: native FS tools excluded)
   │  MCP (rmcp, stdio)
   ▼
tddy-tools --mcp  (PermissionServer)
   ├── exec tools  Read/Write/Shell/…  ──► dispatch_session_tool ──► daemon ExecuteTool (real worktree)
   └── subagent tools (NEW):
          subagent_new_session / subagent_prompt / subagent_cancel
              │  PermissionServer holds sessionId → Box<dyn SubagentSession>
              ▼
          tddy_discovery::subagent::SubagentRegistry  →  FastContextSession
              │  internal READ/GLOB/GREP tool-call ↔ tool-result loop
              ▼
          tddy_discovery::subagent::CodebaseAccess
              ├── Local    — direct host filesystem (co-located subagent)
              └── Managed  — injected dispatch fn (session_tool_client::dispatch_session_tool)
```

`CodebaseAccess` lets the *same* `FastContextSession` either read the host filesystem directly
(when the subagent runs on the same host as the real worktree — e.g. `tddy-sandbox-app` without
`--remote-codebase`) or read through the exact same proxy the main agent's exec tools use (when the
codebase is only reachable via the daemon). `tddy-discovery` never depends on `tddy-tools`; the
managed dispatch function is injected by the caller (`tddy-tools`) as a boxed async closure, keeping
the dependency direction `tddy-tools → tddy-discovery` (already true today via `FastContextBackend`
in `tddy-coder`) and never the reverse.

## User Story

As a developer running Claude Code in managed-codebase mode, I want to hand codebase-discovery
questions to a lightweight local-model subagent — instead of spending the main agent's own
tool-call budget exploring the repo — and keep talking to that same subagent across multiple
questions in one session, so that discovery stays fast and cheap without giving the main agent
direct filesystem access.

## Tool replacement (subagent-declared)

Wiring in a subagent is additive-only today: the three `subagent_*` tools are added, but the main
agent keeps its full exec-tool set, so nothing steers it toward actually using the subagent instead
of grepping/globbing the codebase itself.

A subagent can declare the exec tools it **replaces** (FastContext replaces `Grep`/`Glob` — its own
internal READ/GLOB/GREP loop already covers that ground). When a subagent with a non-empty replaced
set is wired in:

- **Enforcement (hard):** the replaced tools are dropped from the sandboxed Claude CLI's
  `--allowedTools` before the `mcp__tddy-tools__` prefix is applied — a direct call to a replaced
  tool is impossible, not merely discouraged.
- **Guidance (soft):** the managed-codebase appendix in CLAUDE.md/AGENTS.md is rendered to say those
  tools are unavailable and name the subagent that must be used instead.

The declared set has a per-subagent default (`tddy_discovery::subagent_replaced_tools`), carried as
`TDDY_SUBAGENT_REPLACES` into the jail. There is no caller-facing override for it (nor for a
subagent's `model`/`base_url`/`max_turns`) — all of it comes exclusively from the resolved agent's
YAML def (or the builtin `fastcontext` def); the earlier `--fastcontext-url`/`--fastcontext-model`/
`--fastcontext-max-turns`/`--subagent-replaces` flags and their `StartSessionRequest`/
`SessionMetadata` equivalents were removed (see criterion 24).

## Long turns: a grace period, a response id, and `subagent_await`

`subagent_prompt` blocks until the subagent yields. That is the right shape for the calls it was
designed around — a discovery question a 7B model answers in seconds — and the wrong one for what
the roster made addressable: a full coding agent on another host, whose turn is measured in minutes.
The main agent has one tool call in flight and no way to abandon it, so a long turn is
indistinguishable from a hung one, and a client-side deadline anywhere along the path (Claude Code's
own tool timeout, an MCP transport, the LiveKit RPC engine) ends the call while the turn keeps
running — the work is done, the answer is unreachable, and nothing says so.

The fix is to bound the *wait*, not the turn.

**A grace period.** `subagent_prompt` blocks for up to `graceMs` (default
`SUBAGENT_PROMPT_GRACE`, 25 s). A turn that yields inside it returns exactly what it returns today —
`{stopReason, content, usage}`, no new fields — so every fast call, and every existing caller of
one, is untouched. This is deliberately not a timeout: nothing is cancelled at the threshold.

**A response id.** A turn still running at the threshold returns `{responseId, pending: true}`. The
turn continues in the background; its outcome is stored under that id in the same process-wide table
the conversations live in.

**`subagent_await`.** `{responseId, timeoutMs?}` blocks until that turn's outcome is ready or its own
timeout elapses. Ready returns the outcome verbatim — the identical shape `subagent_prompt` would
have returned had it been fast. Not ready returns `{responseId, pending: true}` again, and the agent
calls it again. A polling loop the agent drives, with no deadline of its own to trip over.

### Why these choices

**The dual return shape, rather than always returning a `responseId`.** A single shape would be
tidier, and would break every caller of the fast path and cost every discovery question a second
round trip. The shapes are distinguishable by a key that only ever appears on one of them
(`pending`), and the tool description names both.

**`graceMs` per call, not an environment variable.** How long a caller can afford to block is the
caller's fact, not the host's: a workflow step waiting on a coding agent and a discovery question
mid-edit want different numbers, and both run in the same process.

**Queueing, not refusing, a prompt that arrives mid-turn.** A conversation's history is a single
sequence; two turns running against it concurrently would interleave into it. The second prompt
therefore waits for the first to finish and then runs — and its own `graceMs` covers that wait, so
the queue costs the caller nothing beyond the blocking budget it already named.

**A result stays claimable.** `subagent_await` does not consume the outcome; repeated calls on the
same `responseId` return the same answer. A tool result lost between this process and the main
agent — a truncated transport frame, a compaction, a restarted client — is otherwise an answer that
was computed, paid for, and permanently unreachable.

**Cancelling resolves what is pending.** `subagent_cancel`, and a detach that cancels a conversation
underneath it, close the conversation immediately as they do today, and resolve every pending
response of that conversation as cancelled. The one exception is `subagent_cancel` on a **coding
agent**: it cancels only the running turn (ACP `session/cancel`) and keeps the conversation, its
process and its worktree, answering `{cancelled: true, kept: true}`
([Session agent roster § Coding agents](../daemon/session-agent-roster.md#coding-agents)). An `await` for a turn nobody will ever finish has to
answer, not wait.

### What does not change

The daemon. A remote agent's turn already arrives as a server stream
(`PromptAgentConversation`), consumed to completion by `AgentConversationLink::prompt`; the
background task drives exactly that call. Nothing about the wire, the frame contract, or the
truncation rule moves — only which task is awaiting it.

## Turn control: the budget, the transcript, and the resume

A subagent's turn budget, the record of what it did with the budget, and the ability to send it back
and try again are one surface. They exist because of the failure that has all three missing:
incident 2026-09-26, in which a discovery agent spent ten turns on tool calls that were every one
refused and answered with an invented file, line number and constant value — twice, byte for byte,
because turns run at `temperature: 0.0`.

### `maxTurns` — the budget belongs to the call

`subagent_prompt` and `subagent_resume` each accept an optional `maxTurns`: how many model turns
**that one call** may spend, in place of the agent definition's own budget. Omitted, the
definition's budget applies untouched.

- The caller's figure is bounded to `1..=50`. Outside it, the value is **clamped to the nearer
  bound and the outcome carries `clampedMaxTurns`** saying what was actually applied. Clamping
  rather than refusing keeps an over-eager caller working; reporting it is what stops a caller
  reading an early stop as a finished search.
- **A definition's own budget is never clamped.** It is the operator's configuration, and the
  ceiling exists to bound what a *caller* may spend, not to override a deliberate setting nobody in
  the call asked to change.
- The floor matters as much as the ceiling, and for a sharper reason. The loop runs `0..turns`, so a
  budget of zero runs no turn: nothing is read, no tool call fails, and the total-outage guard —
  which fires on a failure having happened — has nothing to fire on. Control would then reach the
  synthesis turn with a history holding only the prompt, which is the 2026-09-26 fabrication reached
  through a caller-controlled field with no tool outage anywhere.
- A roster entry still carries no turn budget of its own, and editing an agent definition still
  cannot change what a running session may do. The ceiling is what keeps that guarantee true in
  substance: a caller may ask for a longer search, not for an unbounded one.

### Every turn outcome enumerates the messages it appended

Alongside `{stopReason, content, usage}`, a turn outcome carries `messages` — the messages **that
turn appended**, in the order they happened, not the whole history:

```json
"messages": [
  {"id": "m18", "role": "assistant", "tool": null, "toolCalls": ["Read"], "isError": false, "preview": "I'll read the theme interface…"},
  {"id": "m19", "role": "tool", "tool": "Read", "toolCalls": [], "isError": true, "preview": "…its channel is closed",
   "resultSummary": {"error": true}}
]
```

- `id` is opaque and unique for the life of the conversation. Ids come from a counter that only
  rises, **including across a rewind**: an id a rewind discarded is never minted again, so an id
  held from before a rewind addresses nothing rather than silently addressing a different message.
- `role` is `system`, `user`, `assistant` or `tool`. A spelling the reader does not model is refused
  naming it rather than defaulted — describing a message as the wrong speaker misreports who said
  it.
- `isError` is the field whose absence let the incident run: a main agent could see how many
  messages went by, but not that every one of them was a refusal.
- `preview` is a handle, not a copy. It is cut to 240 characters, because one `Read` result in the
  incident was 42 KB and a turn outcome carrying a handful of those would put the agent's context
  back into its caller's — the cost the agent exists to avoid.
- `resultSummary` is the structured facts of a `tool`-role message's result, extracted from the
  result JSON at the moment it is appended and serialized as one externally tagged object —
  `{"read": {…}}`, `{"strReplace": {…}}` — so the caller dispatches on the same name it dispatches
  the tool call on. Per tool: `READ` reports `{firstLine, charsRead, totalLines, truncated}`
  (`firstLine` is the first non-empty line, cut to 120 chars — the only text a summary carries);
  `GREP`/`GLOB` report their match/path counts and totals (a `GREP` asked for `before`/`after`
  context also carries its matches' context lines — see below); `STR_REPLACE` reports
  `{replaced, matchedLines, bytesWritten}`; `SHELL` reports the exit code and output size, or the
  background job's id; `AWAIT`, `WRITE`, `DELETE` and `READ_LINTS` report their ending. A dispatch
  that produced no result — a failure, a rejection, a repeat — summarizes as `{"error": true}`,
  with `isError` remaining the authoritative flag. Every summary is bounded, so a descriptor's
  added byte cost on the final LiveKit frame is capped (~600 bytes per tool-role message, on top
  of the ~960-byte preview bound).

### Grep answers with the lines around each match

A `GREP` call may ask for `before`/`after` context (each 0–50 lines, either alone or together):
every match entry then carries a bounded `context` list — `{lineNumber, text, relation}` each,
`relation` spelled `before` or `after`, in file order — computed from the same source the match
ran against, so the signature-above/body-below question costs one call instead of a `READ` of the
whole file. A line two matches' windows share is attached to exactly one entry (the next match's
`before`, or the last match's `after`), and windows clamp at file edges — fewer lines than asked,
never padding and never an error. Without the arguments the result is byte for byte the
context-free shape, and the window semantics do not move: `truncated`/`total_matches` keep
counting **matches**, so context lines never consume the window. Both codebase paths answer
identically — the managed path folds ripgrep's own `context` events, the local path computes the
same windows from the file's lines.

### A caller's condition on a tool call yields the turn back

A `subagent_prompt` or `subagent_resume` call may carry **`yieldConditions`** — up to 8 conditions,
each naming a tool and what to watch for on its call: an **`outcome`** fact compared for equality
against the call's result summary (`{matchedLines: 0}`, `{exitCode: 1}`, `{matchCount: 0}`,
`{error: true}` — the same vocabulary the result summary reports), or an **`argument`** string
field containing a bounded substring (≤256 chars). Conditions are per-turn-request state: they
apply to this turn only, never the conversation.

When a condition matches, the turn stops **at that call**: the tool result just appended stays in
the transcript, the model is never sent it and takes no further step, and the outcome returns
`stopReason: "yieldedToCaller"` naming the fired condition and the tool message's id — the id
`subagent_resume` consumes. Malformed conditions are rejected before the turn runs, each naming
the offending condition: an unknown tool, a fact that tool's summary cannot carry (a
`matchedLines` condition on a `WRITE` is a refusal, never a condition that silently never fires),
an over-long needle, or too many conditions.

### `subagent_resume` — carry on, or go back and correct

`subagent_resume { sessionId, fromMessageId?, correction?, resetWorktree?, syncWorktree?, maxTurns?, graceMs? }` takes another turn
on an open conversation and **sends no new prompt turn**.

- With neither `fromMessageId` nor `correction` it continues the history as it stands, under a fresh
  budget — the case where a chain was cut short by its budget and re-asking would make the agent
  re-read everything it has already read.
- `fromMessageId` sends the conversation back to that message, discarding everything after it. A
  rewind landing between a tool call and its results **keeps the results**, so the history stays one
  the model accepts. An id the conversation does not hold is an error naming it, never a silent
  continue; so is an unknown `sessionId`. When the conversation has a worktree, the rewind takes its
  files back too — see [A rewind takes the worktree back](#a-rewind-takes-the-worktree-back).
- `correction` appends exactly one corrective instruction after the rewind point. It is what makes a
  rewind able to change anything at all: turns go out at `temperature: 0.0`, so re-sending identical
  context reproduces an identical turn. A rewind offered without a correction would be a feature
  that silently does nothing.
- Present-but-empty is refused for both fields rather than treated as absent, for the same reason
  `subagent_prompt` refuses an empty prompt: a caller that sent a field meant to send something in
  it.
- A resume may carry a **`replacement`** — a `{tool, arguments, result}` the caller substitutes
  for the call that yielded: appended after any rewind and correction as an assistant tool-call
  message plus its tool result, with minted ids, and the turn continues over the appended
  history. The original failed call **stays** in the history (append-only: nothing is rewritten),
  the appended call **never dispatches** — the result is the caller's text, recorded verbatim —
  and a malformed replacement is refused before the turn runs, above the rewind, so the refusal
  never reshapes the history it is refused from.
- A resume queues exactly as a prompt does — a conversation runs one turn at a time — and reports
  `queuePosition` / `queueSize`, `graceMs` and `responseId` identically.

### A coding subagent's permission request is the caller's to answer

A coding subagent (Claude Code, Codex or OpenCode over ACP) asks before it edits or runs something
its policy does not pre-approve. That question goes to **the agent that invoked it**: the turn ends
with `stopReason: "permission_requested"` and a `permissionRequest`
`{ requestId, toolCall: { title, kind, rawInput? }, options: [{ optionId, name, kind }] }`. The
subagent is paused, not finished — its ACP prompt stays in flight, waiting on the answer.

- **The caller answers with `subagent_resume`.** `permission: { requestId, optionId }` delivers one
  of the request's options; `permission: { requestId, cancelled: true }` answers it as cancelled.
  The call returns the rest of that same turn — the same outcome shape, which may be another
  `permission_requested` with a fresh `requestId` — under the grace period and `responseId` /
  `subagent_await` like any turn. The decision is the caller's: it may decide on its own or ask the
  user first; `subagent_resume`'s description says so.
- **Or hands it to the user.** `subagent_resume { sessionId, deferPermissionToUser: "<requestId>" }`
  shows the request with its options in the subagent's conversation dialog on the web and returns
  `{ responseId, pending: true, awaitingUser: true }`; `subagent_await` returns the continuation once
  the user answers. The caller may still answer it itself meanwhile — the first answer wins, and the
  other is refused naming who answered. Combined with `permission` in one call it is refused. See
  [Agent activity pane § The user answers a deferred permission request](../web/agent-activity-pane.md#the-user-answers-a-deferred-permission-request-added-2026-10-25).
- **Always yield.** There is no per-entry auto-allow list.
- **One question at a time.** Requests the agent raises while one is pending queue behind it, oldest
  first. While one is pending, `subagent_prompt` is refused naming its `requestId`; so is a resume
  with no `permission`, or one naming another request, or an `optionId` the request did not offer —
  and the request stays pending. An answer with nothing pending is refused too.
- **Cancelling while one is pending** answers every parked request as cancelled, sends
  `session/cancel`, and waits (bounded, 10 s) for the turn to end as `cancelled`. The conversation
  stays open: the next `subagent_prompt` starts a new turn.
- **Across daemons.** The request rides the final `AgentConversationChunk`
  (`permission_request_json`) and the answer rides `ResumeAgentConversationRequest`
  (`permission_answer_json`), so a conversation another daemon serves behaves the same.
- **`model` agents never ask.** A resume carrying a `permission` to an OpenAI-loop agent is refused
  before the model is called.
- **Headless `claude -p` asks the same way.** Its `--permission-prompt-tool` is tddy-tools'
  `approval_prompt`, which asks the daemon (`ExecToolService.RequestApproval`); the daemon parks the
  request on the conversation, and the caller sees the same `permission_requested` turn and answers
  it with `subagent_resume`. A timeout (60 s), a cancel or a refused route is a denial. A daemon
  renders each headless `claude` turn from `claude.yaml`'s `coding_agent.headless` section: the
  binary the agent registry resolves, `--model`, `--resume`, the approval tool and the MCP
  registration (`<tddyhome>/headless/<conversation>/claude-mcp-config.json`, mode 0600) from its
  slots. When the daemon's coding agents do not load, a headless `claude` launch is refused with the
  load error — never planned by hand. Headless `cursor`, `codex` and `oz` render the same way from
  `cursor.yaml`, `codex.yaml` and `oz.yaml`, with MCP registered as each spec's slot kind: a worktree
  `.cursor/mcp.json` (removed when the conversation closes), `-c mcp_servers.*` overrides, and an
  `--mcp <file>`. When the coding agents do not load, all four are refused. Headless
  `cursor`, `codex` and `oz` cannot ask mid-turn and run under the fixed policy their row names
  ([Session agent roster § Coding agents](../daemon/session-agent-roster.md#coding-agents)).
- **`toolCall.kind` is the agent's ACP tool kind** by its wire name (`edit`, `execute`, `read`, …),
  and `other` when the agent named none. A headless approval names a tool, not a kind, so it reads
  `other`.

### A turn in which no tool call succeeded is an error

When a call's whole budget goes on tool calls of which **none ran**, the turn returns an error
naming the transport failure, and returns it **before any model call**. The guarantee is that
nothing was asked to summarise, not that its answer was discarded afterwards: the synthesis turn
asks for "the specific file:line locations you found" without checking that anything was found, and
a model at `temperature: 0.0` obliges with an invented one.

The conversation is left exactly as the failed call built it and stays promptable. Its history is
the record of what was attempted, so a caller that has fixed the tool channel can carry on from
there, and `subagent_resume` can rewind into it.

A tool that **ran** and exited non-zero is not this condition. One failed call among successful ones
is ordinary traffic, and a call in which some tools worked keeps today's `max_turn_requests` soft
landing unchanged.

**The guard fires at budget exhaustion, and there alone.** A model that ends the turn early with a
final answer after every tool call failed still returns that answer, because the loop never reaches
the exhaustion path where the tally is read — recorded in
[`docs/dev/todo/2026-09-26-the-honest-failure-guard-does-not-cover-a-model-ended-turn.md`](../../dev/todo/2026-09-26-the-honest-failure-guard-does-not-cover-a-model-ended-turn.md).

### What is proven, and where the proof stops

Every conversation in a jailed deployment is a **remote** one: the jail holds no agent definition, so
the turn loop runs on the facilitating daemon and each of these fields crosses
`session_agents.SessionAgentService` (see
[session-agent-roster.md](../daemon/session-agent-roster.md)). That crossing is compile-checked and
covered on either side — `tddy-discovery`'s local-session tests for the loop, the `--mcp` stdio
acceptance tests for the wire shape — but **no test drives `ResumeAgentConversation` end to end**:
the suite that would runs on no CI machine. Recorded in
[`docs/dev/todo/2026-09-26-the-resume-rpc-and-its-turn-budget-have-no-wire-level-test.md`](../../dev/todo/2026-09-26-the-resume-rpc-and-its-turn-budget-have-no-wire-level-test.md).

A second, narrower gap on the same path: a turn's `messages` list rides the final conversation chunk,
and a long one can overflow the chunk-framing threshold —
[`docs/dev/todo/2026-09-26-a-turns-message-list-can-overflow-the-chunk-framing-threshold.md`](../../dev/todo/2026-09-26-a-turns-message-list-can-overflow-the-chunk-framing-threshold.md).

## The conversation worktree: a subagent edits its own tree

A subagent whose definition binds mutation tools (`WRITE`, `STR_REPLACE`, `DELETE`, `SHELL`) does
not write its caller's worktree. Its edits land in a worktree of the **conversation's** own, one
commit per mutating call, and come back to the caller when the conversation ends. This covers the
in-process loop in `tddy-tools` running with Managed access, and a conversation the daemon runs for
an agent attached with [`clone` placement](#a-daemon-run-conversation-of-a-clone-placed-agent).

- **Created lazily.** The conversation's first *mutating* call cuts branch
  `tddy/subagent/<session id>/<conversation id>` and worktree
  `<session worktree>/tmp/subagent-worktrees/<conversation id>` from the caller's `HEAD`. A
  conversation that only reads never creates one. The directory is excluded through the repository's
  `info/exclude`, so it never shows in the caller's `git status`.
- **Seeded with the caller's uncommitted state.** Staged, unstaged and untracked (not ignored)
  changes become **one commit** on the subagent branch; the caller's index, branch and files are left
  as they were. That commit, or `HEAD` when the caller was clean, is the conversation's **base**.
- **Every call of the conversation runs there once it exists**, reads included, so the subagent reads
  what it wrote. Before the first write, a read runs in the session worktree.
- **A conversation id** must be `[A-Za-z0-9._-]`, no leading `.`, at most 64 characters, and not
  break a git ref rule; otherwise it is refused before any git state is created.
- **One commit per mutating call that changed files**, its subject the tool's name, authored as
  `tddy-subagent`. A call is mutating unless it is `READ`, `GLOB`, `GREP`, `SEMANTIC_SEARCH` or
  `READ_LINTS`; the list is fail-closed, so `AWAIT` (a background `SHELL` job writes files while it
  is awaited) and any unknown tool are mutating. A call that changed nothing makes no commit.
- **`worktreeChange` on the tool result** of every mutating call, a sibling of `resultSummary`:

  ```json
  "worktreeChange": {
    "commit": "3f9c2ab",
    "files": { "created": 1, "updated": 2, "removed": 0 },
    "lines": { "added": 41, "removed": 7 }
  }
  ```

  `commit` is present only when a commit was made; a binary file counts as a file and adds no
  lines; a read carries none. It is bounded — counts and a hash, never paths.
- **`subagent_end { sessionId, from?, to? }`** applies the subagent's commits since the base
  (or the [range](#subagent_pull--take-part-of-the-work-now) named) to the caller's
  worktree as **uncommitted changes**, 3-way: where the caller changed the same lines since, the file
  is written with conflict markers. It then deletes the worktree and branch and closes the
  conversation, and answers
  `{"ended": true, "pulled": {"commits": [...], "skipped": [...], "files": {...}, "lines": {...}, "conflicts": ["src/lib.rs"]}}` —
  `pulled` is `null` when the conversation never created a worktree. The caller's `HEAD` never moves
  and no commit is made on the caller's branch. It is refused while a turn is running, naming the
  turn; a failed pull leaves the conversation open so the caller can retry or cancel.
- **`subagent_cancel`** deletes the worktree and branch; nothing reaches the caller. A coding
  agent's conversation is the exception: the cancel stops only its turn and keeps the conversation
  and its worktree.

A subagent's edits therefore reach the caller only through `subagent_pull` and `subagent_end`; a
conversation that is cancelled loses them, which is the point, and the tool descriptions say so. A
coding agent's conversation is closed only by `subagent_end` (which pulls first) or a detach, so
there is no tool that discards its work without applying it —
[`docs/dev/todo/2026-10-25-no-tool-discards-a-coding-agents-conversation.md`](../../dev/todo/2026-10-25-no-tool-discards-a-coding-agents-conversation.md).

Git runs on the facilitating daemon's host, never in the jail: a linked worktree's `.git` points into
the repository's common directory, which a jail mounting only the checkout cannot see. The jail
relays `ExecuteTool{conversation_id}` and the typed `ConversationWorktree` RPC (`Pull`, `PullRange`,
`Remove`, `Reset`, `Diff`, `Sync`) to the host. The host bridge a jail relays on is **bound to the
session the jail was built for**: a request naming any other session is refused with
`PermissionDenied`, and the session's worktree is found the way the token route finds it — under the
session owner's sessions base. The [caller sync](#every-turn-takes-in-the-callers-current-files)
reads the session's uncommitted files, so without that binding the bridge would be a read path into
another session. The host that owns the session worktree needs **git ≥ 2.40** (the sync's
`git merge-tree --write-tree --merge-base`); with an older git every sync fails and refuses its
turn, and `syncWorktree: false` still runs it. The automatic commits skip hooks and signing — every git call runs with
`core.hooksPath=/dev/null` and `commit.gpgsign=false`, and the commit with `--no-verify` — so no
developer hook runs on a subagent's behalf and a signing prompt cannot block a call. That is an
implementation choice the developer has not confirmed; see
[`docs/dev/todo/2026-10-01-subagent-commits-skip-hooks-and-signing-without-consent.md`](../../dev/todo/2026-10-01-subagent-commits-skip-hooks-and-signing-without-consent.md).
Mechanics: [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/docs/conversation-worktree.md).

### Every turn takes in the caller's current files

The usual hand-off is: the subagent finishes a turn, the caller takes some of the work, edits files
itself, and prompts or resumes the conversation. So **every** `subagent_prompt` and `subagent_resume`
first brings the conversation's worktree up to the caller's current files — its `HEAD` plus staged,
unstaged and untracked (not ignored) changes — and the subagent works on what the caller has now.

- **When.** Before the turn's first model call; on a resume that rewinds, after the rewind's
  [reset](#a-rewind-takes-the-worktree-back), so the caller's files merge into the worktree the turn
  will run on.
- **Nothing to do** when the conversation has no worktree yet (its reads already see the caller's
  files), or when the caller's files are exactly what the last sync — or the conversation's start —
  took in.
- **A merge, not an overwrite.** The caller is snapshotted as the conversation's start snapshots it,
  and a **merge commit** is recorded on the conversation's branch: first parent the subagent's tip,
  second parent the caller snapshot, merged 3-way against **the last caller state the conversation
  took in** (the newest sync's snapshot, or the base). The subagent's unpulled commits survive beside
  the caller's changes, and changes the caller already pulled from the subagent are identical on both
  sides and merge cleanly. The worktree is left checked out at the merge.
- **The subagent's own uncommitted changes** (a background job that finished between turns) are
  committed first as its own work, subject `Changes made outside a tool call`.
- **The subagent is told.** When a merge changed files, one user message is appended **last** before
  the turn runs — after any prompt, correction or replacement:

  > The caller changed 3 files since your last turn (+41 −7): README.md, src/lib.rs, src/new.rs. Your
  > worktree now has their versions — re-read before relying on what you read earlier.

  At most 20 paths, then `and N more`; a path holding a control character is shown quoted. It appears
  in the outcome's `messages` like any other message. A merge also lets the subagent read a file again
  that it read before, without the read being refused as a repeat.
- **The outcome reports it**, absent when nothing was merged:

  ```json
  "worktreeSync": {
    "commit": "7d1e0aa",
    "files": { "created": 1, "updated": 2, "removed": 0 },
    "lines": { "added": 41, "removed": 7 },
    "paths": ["README.md", "src/lib.rs", "src/new.rs"],
    "morePaths": 0
  }
  ```

  `paths` are sorted, at most 20; `morePaths` counts the rest. When the caller changed only by what it
  had already pulled from the subagent, the merge is recorded (so the next sync merges against it) but
  changes no file, and nothing is reported or announced.
- **A conflict refuses the turn.** When the caller's changes and the subagent's unpulled work touch the
  same lines, nothing is merged, the branch and worktree are left as they were (uncommitted work stays
  uncommitted), and the turn does not run — no model call is made. The refusal names the conflicted
  paths (at most 20, then `and N more`) and the ways forward: pull the subagent's commits first
  (`subagent_pull`), change the files, or resume with `syncWorktree: false`. A resume that rewound
  stays rewound (and its worktree reset), and the refusal says so — the conversation is consistent,
  not as it was before the call.
- **`syncWorktree`** (boolean, default `true`) on `subagent_prompt` and `subagent_resume`. `false` runs
  the turn on the conversation worktree as it stands. A non-boolean is refused by name.
- **The caller is only read.** Its worktree, index and branch are never touched by a sync.

On the wire it is `ConversationWorktree { sync }` (`SyncOp`), answered `{"sync": {…}}`,
`{"sync": null}` when nothing was merged, or `{"conflicts": [≤ 20 paths], "moreConflicts": n}`.

### A caller's merged changes are never the subagent's work

The subagent's commits are the branch's **first-parent line without merge commits**. Every operation
that lists the subagent's work reads that one listing:

- `subagent_pull` and `subagent_end` apply only subagent commits — never a sync merge — so the caller
  is never handed its own changes back;
- a rewind's reset targets subagent commits only, and `droppedCommits` names subagent commits only; a
  reset past a sync drops that sync too, and the next turn's sync takes the caller's files in again;
- `subagent_diff` takes subagent commits (or the base) as **named** bounds, and refuses a merge commit
  as one; an omitted `to` is the branch tip even when the tip is a sync merge. The diff stays a tree
  diff, so a range that spans a sync includes the caller's merged changes, and the answer says so with
  `"includesCallerChanges": true`.

### A rewind takes the worktree back

`subagent_resume { fromMessageId }` rewinds the transcript; without more, the edits the dropped
messages made would stay in the worktree and the resumed subagent would read a tree its own history no
longer explains. So a rewind **also resets the conversation's worktree**, by default.

- **The target** is the commit of the **last entry the rewind keeps** that made one. The cut already
  extends over the tool results answering the named message, so a call's commit is kept with its call.
  When no kept entry made a commit, the target is the conversation's base.
- **The reset is hard.** The worktree and its branch move to the target, commits past it are dropped
  from the branch, and untracked files they created are removed. **Ignored files are kept**, so build
  output under the worktree survives a reset.
- **`resetWorktree: false`** opts out: the worktree and branch are left as they are, and later
  commits build on them. Absent or `true` resets. A non-boolean is refused by name.
- **The outcome reports it**, beside `messages`:

  ```json
  "worktreeReset": { "to": "3f9c2ab", "droppedCommits": ["9e01d4c", "a77b310"] }
  ```

  `droppedCommits` are short hashes, oldest first. The field is absent when nothing was reset: no
  rewind, `resetWorktree: false`, or a conversation that never made a mutating call (so has no
  worktree). A rewind on a conversation with no worktree resets nothing and creates nothing.
- **It happens before the resumed turn's first model call**, so the subagent's first read sees the
  reset tree.
- **A failed reset refuses the resume** before the transcript is rewound: the conversation is exactly
  as it was, and the error says why. A target that is not one of the subagent's commits — a sync merge
  included — is refused before anything moves.
- A caller's **`replacement`** is never dispatched, so it makes no commit; a reset to a point after a
  replacement lands on the last real commit.
- Nothing reaches the caller's worktree: the reset moves only the conversation's own tree, and
  `subagent_end` still hands over what the branch then holds. Commits the caller had already
  [pulled](#subagent_pull--take-part-of-the-work-now) stay applied; the outcome's `worktreeReset`
  names the dropped ones among them as `droppedPulledCommits`, and is otherwise unchanged.

Applies to the in-process loop with Managed access, like the rest of the worktree. Daemon-run
conversations have no worktree to reset.

### `subagent_diff` — read what a conversation changed

`subagent_diff { sessionId, from?, to? }` returns the unified diff between two points of a
conversation's worktree branch. A turn outcome says, per call, how much changed and which commit
recorded it; this tool shows the change itself, so a caller can look before it ends the conversation.

- **`from` is exclusive, `to` is inclusive** — git's `from..to`, so the same two hashes given to
  `git diff` give the same answer. Both are short hashes: the conversation's base, or a
  `worktreeChange.commit` still on its branch. An omitted `from` is the base; an omitted `to` is the
  branch tip — a sync merge included — so no arguments diffs everything since the base.
- **The reply**:

  ```json
  { "from": "a01b2c3", "to": "3f9c2ab",
    "files": { "created": 1, "updated": 2, "removed": 0 },
    "lines": { "added": 41, "removed": 7 },
    "diff": "diff --git a/src/lib.rs b/src/lib.rs\n…",
    "truncated": false,
    "includesCallerChanges": false }
  ```

  `includesCallerChanges` is `true` when the range spans a [caller sync](#a-callers-merged-changes-are-never-the-subagents-work):
  the text and the counts then include what the caller changed, not only what the subagent did.

- **The text is capped at 64 KiB**, cut at a line boundary, with `truncated: true`. The counts always
  describe the whole range, so a truncated reply still says how large the change is.
- **Binary changes** show as git's `Binary files … differ` line: the text is git's own, produced
  without `--binary`, so no binary payload is carried.
- **Refusals**, each naming what was wrong: a commit that is not in the conversation, including one a
  rewind dropped from the branch, and a named sync merge; a `from` that is not an ancestor of `to`; a conversation with no
  worktree (it never made a mutating call); an unknown `sessionId`.
- **Read-only.** Nothing is written to either worktree, and the tool takes no lock on the
  conversation, so it answers while a turn is running.

On the wire it is `ConversationWorktree { diff }` (`DiffOp { from, to }`, empty meaning omitted); a
conversation without a worktree, or a bound the conversation lacks, answers `FailedPrecondition`.
The daemon arm lives in `run_conversation_worktree_op` in `tddy-session-lifecycle`, shared by the
exec-tool RPC and the jail bridge. Mechanics:
[`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/docs/conversation-worktree.md).

### `subagent_pull` — take part of the work now

`subagent_pull { sessionId, from?, to? }` applies a chosen range of the conversation's commits to the
caller's worktree while the conversation carries on; `subagent_end` takes the same `from` / `to`.

- **Both bounds are inclusive** — the commits a pull names are the commits it applies (unlike
  `subagent_diff`'s `from..to`). Both are short hashes of commits on the conversation's branch,
  `worktreeChange.commit` values; the base and a sync merge are not pullable. An omitted `from` is the earliest commit
  not yet pulled, an omitted `to` is the branch tip.
- **Each commit is applied as its own 3-way apply**, in order, as uncommitted changes, so a conflict
  (markers in the file, path in `conflicts`) is attributable to one commit.
- **The ledger.** The conversation remembers every commit it has pulled. A commit already pulled that
  falls inside the range is **skipped**, never applied twice, and a later `subagent_end` takes only
  what is left. The ledger is held by `tddy-tools` with the conversation and sent with every pull; it
  is not persisted and is dropped when the conversation closes.
- **The reply**:

  ```json
  { "pulled": { "commits": ["3f9c2ab", "9e01d4c"], "skipped": ["a77b310"],
                "files": { "created": 1, "updated": 2, "removed": 0 },
                "lines": { "added": 41, "removed": 7 }, "conflicts": [] } }
  ```

  `pulled` is `null` when the conversation never created a worktree. A range with nothing left to pull
  replies with an empty `commits`; it is not an error.
- **Refusals**: a commit that is not on the branch, a `from` after `to`, a pull while a turn is
  running, an unknown `sessionId`.
- **Nothing is un-applied.** A pull never changes the conversation's branch or worktree, and a rewind
  that drops pulled commits leaves them in the caller's worktree.

On the wire it is `ConversationWorktree { pull_range }` (`PullRangeOp { from, to, already_pulled }`,
empty meaning omitted); a bound the conversation lacks answers `FailedPrecondition`. A range is
applied commit by commit and a failure part-way leaves the commits applied so far in the caller's
worktree without recording them in the ledger. Mechanics:
[`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/docs/conversation-worktree.md).

### A daemon-run conversation of a `clone`-placed agent

An agent is attached with a **placement** (`session_agents.AgentPlacement`): `shared` (the default) or
`clone` — see [session agent roster § Placement](../daemon/session-agent-roster.md#placement--shared-or-clone).
A `shared` agent's conversations the daemon runs work the session worktree directly, as a teammate
in the same checkout. A `clone`-placed agent's conversations each work on a conversation worktree of
their own, the same branch and directory an in-process conversation gets:

- **Cut at open.** The daemon creates the conversation worktree when the conversation opens, not on
  its first write, because a coding agent's working directory has to exist before it starts.
- **Every turn takes in the caller's current files first**, exactly as an in-process turn does; a
  conflict refuses the turn before the agent sees it, and `syncWorktree: false` skips the sync.
- **A model agent** runs its exec calls in the conversation worktree (`ExecuteTool{conversation_id}`
  through `run_in_conversation`), one commit per mutating call, and its loop announces a merged sync
  to its model.
- **A coding agent** launches with the conversation worktree as its working directory, and its
  `tddy-tools --mcp` server is handed `TDDY_CONVERSATION_ID`, so its exec calls run there too.
  Whatever a turn changed is **one commit** on the conversation branch when the turn ends, failed
  turns included. A merged sync's notice is prefixed to the next prompt the agent is sent; a turn
  with no prompt (answering a permission request) carries none, and the notice waits for the next
  prompt-bearing turn. A prompt-bearing turn that fails keeps its notice for the next one.
- **`subagent_diff`, `subagent_pull` and `subagent_end`** read and take a `clone` conversation's
  branch through the daemon's `ConversationWorktree` operations (`Diff`, `PullRange`, `Remove`).
  For a `shared` conversation there is nothing of its own to take: `subagent_diff` is refused,
  `subagent_pull` and `subagent_end` answer `pulled: null`, and the tool descriptions say so.

A peer-owned conversation (`open_owned`) and a remote agent's placement are not covered: they work
the clone the owning daemon holds.

### Known gaps

- A `tddy-tools` process that dies without ending or cancelling its conversations leaves the branch
  behind —
  [`docs/dev/todo/2026-09-30-an-abandoned-subagent-conversation-leaves-its-branch.md`](../../dev/todo/2026-09-30-an-abandoned-subagent-conversation-leaves-its-branch.md).
- A peer-owned daemon-run conversation still writes its owner's clone directly —
  [`docs/dev/todo/2026-09-30-daemon-run-subagent-conversations-still-write-the-session-worktree.md`](../../dev/todo/2026-09-30-daemon-run-subagent-conversations-still-write-the-session-worktree.md).
- A `clone` coding agent's permission-answer turn carries no sync notice; the notice rides on the
  next prompt instead, because an ACP permission answer has no text to carry it.
- No test runs the `tddy-tools` MCP process end to end against a real daemon for a `clone`
  conversation; the dispatch choice and the daemon's `ConversationWorktree` operations are each
  tested on their own.
- `subagent_end` can race a prompt arriving between its pending check and the retire —
  [`docs/dev/todo/2026-10-01-subagent-end-races-a-prompt-and-ignores-a-failed-cancel.md`](../../dev/todo/2026-10-01-subagent-end-races-a-prompt-and-ignores-a-failed-cancel.md).
- A range pull that fails part-way (a git error after some commits applied) reports the error and
  records none of the commits it applied, so a retry applies them again.
- A background job the subagent started does not take the worktree's lock, so a write it makes while
  a caller sync runs can be lost, or committed as a later turn's work — backlog entry *A background
  job can race the caller sync*.
- A headless coding agent opens only `clone`-placed, only as the daemon's own OS user, and only in an
  unmanaged session: `cursor`, `codex` and `oz` get the tddy-tools MCP server but cannot withdraw
  their native tools —
  [`docs/dev/todo/2026-10-25-headless-cursor-codex-oz-cannot-withdraw-native-tools.md`](../../dev/todo/2026-10-25-headless-cursor-codex-oz-cannot-withdraw-native-tools.md).
- Every merge on the branch's first-parent line is read as a caller sync, so a merge a host-run
  subagent made itself with `git merge` would be left out of every pull and taken as the last caller
  state; a jailed subagent cannot make one — backlog entry *A merge the subagent makes itself is read
  as a caller sync*.

## Acceptance Criteria

### Subagent session lifecycle (`tddy-discovery`)

1. `SubagentRegistry::create("fastcontext", config)` returns a `Box<dyn SubagentSession>`; an
   unknown name returns a typed error, not a panic or a silent default.
2. A `FastContextSession` retains its message history across multiple `prompt()` calls — a second
   `prompt()` sees the model's and tool results from the first, matching a real multi-turn
   conversation rather than resetting each call.
3. `prompt()` returns `stop_reason: EndTurn` when the model produces a `<final_answer>`, and
   `stop_reason: MaxTurnRequests` when the configured per-prompt turn budget is exhausted with no
   `<final_answer>` — never panics, never loops forever.
4. `CodebaseAccess::Local` executes READ/GLOB/GREP against the local filesystem (same semantics as
   `ToolExecutor::Local`).
5. `CodebaseAccess::Managed` maps READ/GLOB/GREP to `Read`/`Glob`/`Grep` and dispatches them through
   an injected async function rather than `ToolExecutor::Remote`'s own HTTP client — the same
   function `tddy-tools` already uses for its exec-tool proxying
   (`session_tool_client::dispatch_session_tool`), so a managed subagent and the main agent's exec
   tools share one transport-detection path.

### MCP surface (`tddy-tools`)

6. With `TDDY_SUBAGENT=fastcontext` set, `tools/list` over the real MCP stdio wire includes
   `subagent_new_session`, `subagent_prompt`, and `subagent_cancel`; without it, none of the three
   are present.
7. `subagent_new_session` with a caller-supplied `sessionId` uses that exact id — the main agent, not
   the subagent server, decides the conversation id (matching the plan's "main agent decides the
   conversation ID" requirement).
8. `subagent_prompt` against a `sessionId` opened by `subagent_new_session` returns
   `{ stopReason, content }`; a second `subagent_prompt` call against the same `sessionId` continues
   the same conversation (criterion 2, exercised end-to-end over the MCP wire).
9. `subagent_prompt` against an unknown `sessionId` returns an error result (`is_error:true`), not a
   panic and not a silently-created new session.

### Allowlist (`tddy-sandbox-recipes`)

10. The sandboxed Claude CLI `--allowedTools` list includes
    `mcp__tddy-tools__subagent_new_session`, `mcp__tddy-tools__subagent_prompt`, and
    `mcp__tddy-tools__subagent_cancel` when a discovery subagent is enabled for the session, and
    omits all three when it is not.

### `tddy-sandbox-app` spawn wiring

11. `--codebase-mode managed` is accepted and is equivalent to today's `--remote-codebase`; the
    latter remains a working (deprecated) alias.
12. `--specialized-agent fastcontext` is threaded into the spawned sandbox's environment so the
    in-jail `tddy-tools --mcp` process constructs a `fastcontext` subagent on demand, using that
    def's own YAML-declared `base_url`/`model`/`max_turns` (see criterion 24 — there is no
    caller-facing override).

### Tool replacement (`tddy-discovery`, `tddy-sandbox`, `tddy-sandbox-recipes`, `tddy-sandbox-app`)

13. `tddy_discovery::subagent_replaced_tools("fastcontext")` returns `["Grep", "Glob"]`; an unknown
    subagent name returns an empty set (no panic, no fabricated tool name).
14. `tddy_discovery::resolve_replaced_tools(name, override_csv)` returns the declared default when
    `override_csv` is `None` or empty, and the override's tool names (normalized to the exec
    catalog's casing) when non-empty — the override always wins over the default, never merges with
    it. A token that doesn't match a known exec tool is dropped rather than passed through.
15. `tddy_coding_agent_specs::claude_tools::build_claude_allowlist(subagent_enabled, replaced)` omits
    `mcp__tddy-tools__<Tool>` for every `Tool` in `replaced`, while every other exec tool from
    `tddy_coding_agent_specs::claude_tools::workspace_exec_tool_names()` (plus `AskUserQuestion`, plus the subagent tools when
    `subagent_enabled`) is still present. An empty `replaced` slice reproduces today's full-exec
    allowlist exactly (no regression for sessions without a replacing subagent).
16. `tddy_sandbox::context_dir::sandbox_remote_appendix(subagent, replaced)` — when `replaced` is
    non-empty — states that those tools are not available as direct tools and names the subagent
    that must be used for them, in addition to (not instead of) listing the still-available exec
    tools. When `replaced` is empty, the rendered text is unchanged from today's appendix.
17. ~~`tddy-sandbox-app`'s `subagent_env_overlay` sets `TDDY_SUBAGENT_REPLACES` only when an
    explicit override is given~~ — superseded by criterion 24: there is no override anymore.
    `TDDY_SUBAGENT_REPLACES` always carries the resolved def's own declared `replaces`
    (normalized), set unconditionally whenever exactly one agent is wired.
18. ~~`tddy-daemon`'s own sandboxed-session path threads `StartSessionRequest`'s
    `fastcontext_url`/`fastcontext_model`/`fastcontext_max_turns`/`subagent_replaces` fields~~ —
    those fields were removed (criterion 24), along with the `discovery_subagent` field itself
    (criterion 24) and its parallel `TDDY_SUBAGENT_FASTCONTEXT_*` env mechanism. `specialized_agents`
    (even a single-element array) is the only wiring path, for both new-session start and resume.

### Tool replacement, generalized to the specialized-agent array

[specialized-subagents.md](specialized-subagents.md) generalized subagent wiring from one hardcoded
name to an array of YAML-defined `SpecializedAgentDef`s, but shipped with no tool-replacement
wiring for that array path — only the single-name `discovery_subagent` path (criteria 13-18 above,
since removed) enforced/rendered replaced tools. The following criteria connect the two: every
specialized agent in the array can declare its own replaced-tool set, and `tddy-sandbox-app` is
fully migrated onto the array model.

19. `SpecializedAgentDef` gains a `replaces: Vec<String>` field (`#[serde(default)]` — absent in
    YAML defaults to `[]`, replacing nothing). `builtin_fastcontext_def()` sets
    `replaces: ["Grep", "Glob"]`, matching criterion 13's single-name default exactly (single
    source of truth — `tddy_discovery::subagent::subagent_replaced_tools("fastcontext")` now derives
    from this field rather than a separate hardcoded literal).
20. `tddy_discovery::subagent::normalize_replaced_tools(tokens)` trims, case-insensitively matches
    against the canonical exec-tool catalog, canonicalizes casing, drops unrecognized tokens, and
    de-duplicates preserving first-occurrence order.
    `resolve_replaced_tools_for_defs(defs: &[SpecializedAgentDef])` unions every def's own
    `replaces` list through that same normalization — the array-model counterpart to criterion 14's
    single-name `resolve_replaced_tools`.
21. `tddy_sandbox::context_dir::sandbox_remote_appendix(replacements: &[SubagentReplacement])`
    accepts one entry per active agent (`SubagentReplacement { name, replaced }`) and renders a
    per-agent breakdown — each agent named next to the tools it specifically replaces, not a single
    flattened list — plus an "pass `agent: "<name>"` to select which subagent" hint when more than
    one agent is active. An empty `replacements` slice (or one where every entry's `replaced` is
    empty) reproduces today's unchanged appendix (no regression for sessions without a replacing
    subagent). `SandboxContextDir::create_with_subagent` takes the same `&[SubagentReplacement]`
    slice, replacing its old single `(subagent: Option<&str>, replaced: &[&str])` signature.
22. `tddy-daemon` has a single wiring path: `specialized_agents` (array — even a single-element
    array selects exactly one agent). `ConnectionServiceImpl::resolve_specialized_agent_defs`
    resolves `specialized_agents` names once per call (unknown name ⇒ `InvalidArgument`, naming the
    unresolvable agent); `specialized_subagent_env` builds the `TDDY_SUBAGENT`/`TDDY_SUBAGENTS_JSON`
    env pair from the already-resolved defs. The per-agent `SubagentReplacement` list feeds
    `prepare_context_dir_with_subagent` for both the sandboxed CLI start
    (`svc_start_sandboxed_cli_harness_session`, through `prepare_jail_context_dir`) and its relaunch
    (`svc_resume_sandboxed_cli_harness_session`, through `refresh_relaunch_context_dir`), so a
    resumed session re-resolves and re-wires the same defs it started with. There is no
    `discovery_subagent` field, and therefore no mutual-exclusivity concern to guard against.
23. `SessionMetadata` has a `specialized_agents: Vec<String>` field
    (`#[serde(default, skip_serializing_if = "Vec::is_empty")]`) — omitted from `.session.yaml` when
    empty, defaults to empty for legacy files without the key. `resume_sandboxed_claude_cli_session`
    reads `meta.specialized_agents` and passes it straight through to `relaunch_sandboxed_runner`
    (criterion 22), so a resumed session's specialized-agent wiring survives a daemon restart. There
    is no `discovery_subagent` field on `SessionMetadata` to fold in.
24. `tddy-sandbox-app` is migrated off the single-subagent-only flag set onto the array model:
    `--specialized-agent <name>` (repeatable) + `--agents-dir` (default `<session-base>/agents`) is
    the only way to wire a subagent in — **no backwards compatibility was retained**.
    `--discovery-subagent` (the deprecated single-name alias) was removed entirely, not merely
    deprecated: from `tddy-sandbox-app`'s CLI, from `StartSessionRequest`'s proto field 19, from
    `SessionMetadata`, and from `tddy-daemon`'s request handling — a caller wanting exactly one agent
    passes a single-element `specialized_agents`/`--specialized-agent` value. **The legacy
    `--fastcontext-url`/`--fastcontext-model`/`--fastcontext-max-turns`/`--subagent-replaces`
    override flags were also removed entirely** (from `tddy-sandbox-app`'s CLI and
    `SubagentSpawnConfig`, from `StartSessionRequest`'s proto fields 20-23 — now `reserved` — and
    daemon threading, and from `SessionMetadata`): every specialized agent's configuration comes
    exclusively from its resolved YAML def (or the builtin `fastcontext` def), with no
    caller-facing override at any layer. `spawn::subagent_env_overlay(defs)` emits `TDDY_SUBAGENT`
    (comma names) + `TDDY_SUBAGENTS_JSON` (serialized defs) for any number of agents, plus
    `TDDY_SUBAGENT_REPLACES` in the single-agent case (always the def's own declared `replaces`) —
    the same env shape `tddy-sandbox-runner` and `tddy-tools --mcp` already consume via
    `TDDY_SUBAGENTS_JSON` (criterion 9). This closes out `docs/ft/coder/specialized-subagents.md`
    ACs 11-12 (previously tracked as unimplemented in `docs/dev/TODO.md`).

### Asynchronous prompt turns (`tddy-tools`)

25. `subagent_prompt` blocks for at most a grace threshold — `graceMs` when the call names one,
    otherwise `SUBAGENT_PROMPT_GRACE` (25 s). A turn that yields inside the threshold returns
    `{stopReason, content, usage}` with no `responseId` and no `pending` key: a fast call is
    byte-for-byte what it is today, and a caller written against that shape needs no change.
26. A turn still running at the threshold returns `{responseId, pending: true}` and is **not**
    cancelled — the turn continues in the background and its outcome is stored under `responseId`.
27. `subagent_await` takes `{responseId, timeoutMs?}` and blocks until that turn's outcome is ready
    or its own timeout elapses (`timeoutMs` when named, else the same 25 s default). Ready returns
    the outcome in the identical `{stopReason, content, usage}` shape `subagent_prompt` returns;
    not ready returns `{responseId, pending: true}`, so the agent retries rather than treating the
    turn as lost.
28. A turn that *fails* is stored as its failure: `subagent_await` returns the
    `{error, is_error: true}` result the synchronous call would have returned, rather than reporting
    a turn that will never produce an answer as forever pending.
29. Awaiting is non-destructive and repeatable: two `subagent_await` calls on the same `responseId`
    return the same outcome. An unknown `responseId` is an error naming it — never a hang.
30. A `subagent_prompt` that arrives while a turn is already running on that `sessionId` **queues**
    behind it and runs after it, in call order. The queued call's own grace threshold covers the
    wait, so a call that does not reach the front in time returns `{responseId, pending: true}` like
    any other slow turn.
31. `subagent_cancel` on a conversation with a turn in flight closes it immediately (a coding
    agent's is kept, and only its turn cancelled), and resolves every pending response of that conversation as cancelled — so a later
    `subagent_await` on one of those ids answers instead of waiting for a turn nobody will finish.
    A conversation cancelled because its agent was detached resolves its pending responses the same
    way.
32. Token accounting is unchanged by *where* a turn ran: once a background turn ends, `subagent_list`
    and the accounting file report its usage and its increment to `turns`. While it is in flight they
    report the conversation's pre-turn totals — never a partial turn's.
33. The sandboxed Claude CLI's `--allowedTools` includes `mcp__tddy-tools__subagent_await` exactly
    when it includes `mcp__tddy-tools__subagent_prompt`. An agent that can be handed a `responseId`
    and cannot call `subagent_await` has been given a receipt it can never redeem.
34. The advertised `subagent_prompt` description states both return shapes and names
    `subagent_await` as what collects the pending one — the schema is the only place the main agent
    can learn that a `responseId` is not an error.

### Turn control (`tddy-discovery`, `tddy-tools`, `tddy-sandbox-recipes`)

35. `subagent_prompt` accepts `maxTurns` and honours it **for that call only**: a later call on the
    same conversation with no `maxTurns` runs on the agent definition's budget again.
36. A `maxTurns` outside `1..=50` is clamped to the nearer bound and the outcome carries
    `clampedMaxTurns` with the applied figure; a value inside the range is not reported as clamped.
    A definition's own budget above the ceiling stands unclamped.
37. A `maxTurns` that is not a whole number of turns is refused naming the field, never ignored.
38. Every turn outcome — `subagent_prompt`, `subagent_await`, `subagent_resume` — carries
    `messages`: the messages that turn appended, each with `id`, `role`, `tool`, `toolCalls`,
    `isError`, a `preview` **shorter than the payload it previews**, and — on a `tool`-role
    message — a bounded `resultSummary` naming the tool's facts (`read`, `strReplace`, `shell`,
    …; `{"error": true}` when the dispatch produced no result).
39. Message ids are unique for the life of the conversation, and an id discarded by a rewind is
    never minted again.
40. `subagent_resume` with `sessionId` alone continues the conversation and sends no new prompt
    turn; the next request the provider receives carries the existing history and no appended user
    message.
41. `subagent_resume { fromMessageId }` discards every message after that id, and the rewound
    history — compared element-wise, not by length — is what the next turn is sent. A rewind never
    separates a tool-call message from its results.
42. `subagent_resume { correction }` appends exactly one corrective user message, in final position
    after the rewind point.
43. An unknown `sessionId` or `fromMessageId`, and a present-but-empty `fromMessageId` or
    `correction`, are in-band error results naming the cause — never a silent continue and never a
    protocol error.
44. A call whose every tool call failed returns an error naming the transport failure and makes
    **no synthesis model call**: a budget of *N* causes the provider to receive exactly *N*
    requests, never *N*+1. A call in which some tool calls succeeded keeps the `max_turn_requests`
    landing unchanged, and one failed call among successful ones is not an outage.
45. A conversation whose call failed that way is still open and can be rewound into: a following
    `subagent_resume` sends a history that still contains the failed call's tool exchanges.
46. `subagent_resume` is advertised in the MCP catalog exactly where `subagent_prompt` is — gated on
    the same roster condition, with `fromMessageId`, `correction` and `maxTurns` in its schema —
    and is present in the sandboxed Claude CLI `--allowedTools` list exactly where
    `mcp__tddy-tools__subagent_prompt` is. The two lists are separate and hand-maintained, so a
    tool that reaches only one of them is advertised and uncallable — which reads to the main agent
    as an agent that is not registered.

### Conversation worktree (`tddy-subagent-worktree`, `tddy-discovery`, `tddy-tools`, `tddy-sandbox-recipes`, `tddy-session-lifecycle`)

47. A conversation that only reads never creates a worktree or a branch.
48. The first mutating call creates `<session worktree>/tmp/subagent-worktrees/<conv>` on
    `tddy/subagent/<session>/<conv>`, cut from the caller's `HEAD`; the caller's uncommitted changes,
    untracked files included, are one commit on that branch, and the caller's index, branch and files
    are unchanged. The worktree never appears in the caller's `git status`.
49. After creation, reads see the subagent's own writes.
50. Each mutating call that changed files makes exactly one commit; one that changed nothing makes
    none. `AWAIT` and unknown tools are mutating.
51. `worktreeChange` reports created / updated / removed files, added / removed lines, and the
    commit's short hash when one was made; a read carries none.
52. An unsafe conversation id is refused before any git state is created.
53. `subagent_end` applies base..tip to the caller's worktree as uncommitted changes, 3-way, with
    conflict markers and the conflicted paths reported; the caller's `HEAD` does not move. It deletes
    the worktree and branch and closes the conversation, and is refused while a turn runs.
54. `subagent_cancel` deletes the worktree and branch; the caller's worktree is unchanged. A coding
    agent's conversation keeps both, and only its turn is cancelled.
55. `subagent_end` is advertised beside `subagent_cancel` and allowlisted in the sandbox recipes
    exactly where `subagent_cancel` is.
56. A rewind resets the worktree to the commit of the last kept entry that made one, and to the
    conversation base when none did; untracked files the dropped calls created are removed and
    ignored files are kept.
57. The reset happens before the resumed turn's first model request, and the outcome reports
    `worktreeReset { to, droppedCommits }` (short hashes, oldest first).
58. `resetWorktree: false`, a resume without a rewind, and a conversation without a worktree ask for
    no reset and report none; a rewind creates no worktree.
59. A failed reset refuses the resume and leaves the transcript un-rewound.
60. `subagent_resume` advertises `resetWorktree` as a boolean.
61. `subagent_diff` with no arguments returns the diff base..tip; `from` (exclusive) and `to`
    (inclusive) select exactly the changes after `from` through `to`, and the text is git's own for
    that range.
62. The counts describe the whole range; text past 64 KiB is cut at a line boundary and marked
    `truncated`.
63. A commit outside the conversation, a commit a rewind dropped, and a `from` that is not an
    ancestor of `to` are refused; a conversation without a worktree is refused with
    `FailedPrecondition`, as is an unknown conversation by the tool.
64. A binary change shows as `Binary files … differ`.
65. `subagent_diff` is advertised, readable while a turn runs, and allowlisted in the sandbox recipes
    exactly where `subagent_cancel` is.
66. `subagent_pull` with no range applies every commit not yet pulled, oldest first, each as its own
    3-way apply; `from` and `to` are both inclusive.
67. A commit already pulled is skipped and reported in `skipped`, by `subagent_pull` and by
    `subagent_end`; a range with nothing left to pull applies nothing and is not an error.
68. `subagent_end { from, to }` pulls the range, then deletes the worktree and branch.
69. A commit not on the branch and a `from` after `to` are refused; a pull while a turn runs is
    refused; a pull never changes the conversation's branch or worktree.
70. A rewind that drops pulled commits names them in `worktreeReset.droppedPulledCommits`.
71. `subagent_pull` is advertised and allowlisted in the sandbox recipes exactly where
    `subagent_cancel` is.

### Caller sync (`tddy-subagent-worktree`, `tddy-discovery`, `tddy-tools`, `tddy-session-lifecycle`)

72. ✅ A prompt or resume after the caller edited a file runs the turn on a worktree holding the
    caller's edit.
73. ✅ The subagent's unpulled commits survive the sync; the merge's first parent is the subagent's
    tip.
74. ✅ Changes the caller already pulled merge without conflict.
75. ✅ Nothing is merged, and no notice is sent, when the caller's files have not changed since the
    last sync — or when the conversation has no worktree.
76. ✅ A conflict refuses the turn before any model call, names every conflicted path (at most 20,
    then a count), and leaves the branch and worktree as they were; after a rewind the refusal says
    the rewind stands.
77. ✅ The notice names the changed paths (at most 20, then a count) and is the last message before
    the turn.
78. ✅ `worktreeSync` reports the merge commit, counts and paths; absent when nothing merged.
79. ✅ `syncWorktree: false` on prompt or resume skips the sync; both tools advertise it as a boolean.
80. ✅ A rewind's reset runs before the sync; a reset past a sync drops it and the next sync takes the
    caller's files in again.
81. ✅ Pulls never apply a sync merge; `droppedCommits` and reset targets are subagent commits only.
82. ✅ `subagent_diff` refuses a merge commit as a named bound, diffs to a tip that is a sync merge
    when `to` is omitted, and marks a range that spans a sync with `includesCallerChanges`.
83. ✅ Uncommitted changes in the conversation worktree are committed as the subagent's before a sync.
84. ✅ A relayed `ConversationWorktree` call naming a session other than its jail's is refused with
    `PermissionDenied`, and nothing reaches that session's worktree.

Verified at the request seams and against real git repositories; **no test runs a real jail end to
end** (this needs a sandbox the development host cannot start).

### Coding-subagent permission requests (`tddy-discovery`, `tddy-coding-subagent`, `tddy-session-agents`, `tddy-tools`)

- [x] A subagent permission request ends the call with `permission_requested` and the request's tool call and options.
- [x] `subagent_resume` with an option continues the same subagent turn, and the agent receives that option.
- [x] A cancelled answer reaches the agent as cancelled.
- [x] A continuation longer than the grace period returns a `responseId` and is awaitable (the generic resume path; no permission-specific test).
- [x] A prompt while a request is pending is refused naming the request.
- [x] A resume naming another request id, or with no permission, is refused naming the pending one.
- [x] `subagent_cancel` while pending returns `cancelled` and the agent sees the request cancelled.
- [x] The same holds when the conversation is served by another daemon — proven in two halves: the in-jail client's frame parse and resume encode, and the daemon's frames.
- [x] `deferPermissionToUser` returns a pending outcome marked `awaitingUser`, and `subagent_await` returns the continuation once the user answers.
- [x] A deferral combined with `permission` is refused naming both.
- [x] The caller may still answer a deferred request; its answer is delivered at once and its call refused as delivered; the first answer wins and a later one is refused naming who answered.

## Non-goals (out of scope for v1)

- Live catalog fetch of subagent tool schemas over the transport (mirrors the existing
  `exec_tool_catalog()` limitation — see remote-codebase-mode.md AC16).
- Streaming partial subagent output back to the main agent mid-turn. A turn still yields exactly
  once, as a whole answer; what "Long turns" below adds is a way to stop *waiting* for it, not a
  way to watch it arrive.
- ~~Subagents other than FastContext~~ — addressed by
  [specialized-subagents.md](specialized-subagents.md): the registry now resolves any number of
  YAML-defined agents (`<tddyhome>/agents/*.yaml`), not just the hardcoded `"fastcontext"` factory.
- Renaming the internal `RemoteToolEnv` / `TDDY_REMOTE_*` wire vocabulary to "managed" — only the
  user-facing surface (CLI flags, help text, context-dir appendix prose, docs) is renamed; the
  daemon/sandbox IPC wire and its tests are left alone.
- ~~A UI/CLI picker for choosing which subagents to wire~~ — addressed by
  [specialized-subagents.md](specialized-subagents.md) for the daemon-driven web UI (a collapsible
  "Managed codebase" multi-select in session creation); the standalone `tddy-sandbox-app` CLI
  picker remains flag-driven only (tracked in `docs/dev/TODO.md`).
- Extending tool-replacement enforcement to the `tddy-coder --remote` path (that path does not wire
  subagents at all today — see `docs/dev/TODO.md`).
- Per-tool replacement policies beyond a flat replaced-set (e.g. partial replacement of `Grep` for
  some file types only).
- **Peer-owned daemon-run conversations** (`open_owned`, a peer's `RemoteAgentSession`) have no
  conversation worktree; their calls run on the owning daemon's clone, and nothing is synced.
- Syncing **during** a turn — a caller editing while a turn runs is picked up by the next turn.
- Resolving a caller-sync conflict automatically.
- **Sweeping orphaned conversation worktrees and branches.**
- Un-applying a pulled commit from the caller's worktree, and persisting the ledger across a `tddy-tools` restart.
- Diffing against the caller's worktree, and path filters on `subagent_diff`.

## Standalone launcher (`./claude-sandbox`)

A one-command launcher wraps `tddy-sandbox-app` for the common case of running a sandboxed Claude
Code session against the **current directory as a managed (unmounted) repo**, with specialized
subagents wired in from a single YAML config. It lives at the tddy-coder repo root as
`./claude-sandbox` and is invokable from any CWD (symlink-safe root resolution).

```bash
cd ~/my/project
claude-sandbox -c ~/sandbox-config.yaml -- "implement the login form"
```

### What the launcher does

- Resolves the tddy-coder repo root from its own real location (symlink-safe), so it works whether
  invoked by absolute path or via a PATH symlink from any directory.
- Passes `$PWD` as `--repo` (the managed repo the sandbox's `mcp__tddy-tools__*` calls operate on).
- Resolves the host `claude` binary to an absolute path — the jail's `PATH` is only
  `/usr/bin:/bin`, so a bare name (or a wrapper shim that re-execs `claude` from `PATH`, e.g.
  Superset's `~/.superset/bin/claude`) would fail to resolve inside the jail. `resolve_claude()`
  prefers `~/.local/bin/claude`, then scans `PATH` skipping `*/.superset*/bin` dirs; override with
  `--claude-binary /path/to/claude`. The launcher hands the result to `tddy-sandbox-app --agent claude`
  as `TDDY_CLAUDE_BINARY`, the override `claude.yaml` declares, because the app has no binary flag.
- Builds `tddy-sandbox-app` + `tddy-tools` + `tddy-sandbox-runner` via
  `nix develop "$ROOT" --profile "$ROOT/.nix-profile" -c cargo build` into one target dir (they
  must sit as siblings — `tddy-sandbox-app` resolves the other two as siblings of its own
  executable). `--release` switches to the release profile; `--no-build` skips the build step.
- Execs the built `tddy-sandbox-app` binary on the host so it inherits `claude` on `PATH`.

### Flags

| Flag | Purpose |
|------|---------|
| `-c` / `--config <yaml>` | `SandboxAppConfig` YAML (see below); CLI flags override config values |
| `--release` | Build with the release profile (default: debug) |
| `--no-build` | Skip the cargo build step (assumes binaries already built) |
| `--claude-binary <path>` | Override the `claude` binary resolution (passed on as `TDDY_CLAUDE_BINARY`) |
| Any other flag | Forwarded to `tddy-sandbox-app` |
| `-- <args>` | Forwarded verbatim to the in-jail `claude` (after fixed flags + MCP allowlist, before the MCP args — a trailing positional prompt therefore lands last) |

### YAML config (`sandbox-config.example.yaml`)

A starter config lives at the repo root. Schema: `packages/tddy-sandbox-app/src/config.rs`
(`SandboxAppConfig`, `deny_unknown_fields`). Every field is optional; equivalent CLI flags override
config values. The config carries:

- `model`, `permission_mode`, `codebase_mode` (`managed` | `mounted`).
- `subagents:` — a list of full inline `SpecializedAgentDef`s (same schema as
  `<tddyhome>/agents/*.yaml`). Declaring one here **both defines and activates** it and overrides a
  same-named builtin, so e.g. `fastcontext` can be re-pointed at a local Ollama server
  (`base_url: http://localhost:11434`) with no `--specialized-agent` flag and no agents dir.
- `claude_args:` — extra args always forwarded to the in-jail `claude` (before any `-- <args>` from
  the command line).
- `mcp_log_level:` — `RUST_LOG` for the in-jail `tddy-tools --mcp` server (see "Observability"
  below).

`tddy-sandbox-app`'s `config::resolve_session_agents` merges named + inline + `agents_dir` defs;
`--model` is optional (defaults after config merge).

### Egress: plain-HTTP forward proxy

The sandbox egress shim was originally CONNECT/HTTPS-only, so the subagent's plain-HTTP
`POST http://localhost:11434/...` (absolute-form via `HTTP_PROXY`) hit the shim's "everything else
→ 404" branch. The shim now also supports a **forward-proxy path**:
`rewrite_http_proxy_request` rewrites absolute-form → origin-form and extracts host:port;
`handle_http_forward` opens a relay tunnel (the host owns the outbound socket — no jail net rule
needed) and streams. The CONNECT handler was refactored to share `open_relay_tunnel` +
`pump_tunnel`. As a result, `base_url: http://localhost:11434` works as-is — in managed mode the
subagent's HTTP to `localhost` is relayed to the host by the egress shim (the same mechanism the
default FastContext `:30000` endpoint already relies on).

### Context size for Ollama-hosted models

Ollama's `/v1/chat/completions` endpoint **cannot set `num_ctx` per request** (rejected upstream —
ollama/ollama#6137); its 4096 default is too small for repo exploration (the model overruns and
loops). The Ollama-recommended route is a Modelfile variant that bakes the context length into a
named model: `fastcontext-tools-32k.Modelfile` (`FROM fastcontext-tools:latest` +
`PARAMETER num_ctx 32768`) → `ollama create fastcontext-tools-32k`. Point the config's `model:` at
the variant. No code change — the sandbox config's existing `model:` field is the knob.

### Observability: persisted MCP/subagent logs

The agent's MCP slot registers the `tddy-tools --mcp` server with an `env` block. The app's exec plan
sets `TDDY_TOOLS_LOG_FILE` → `<session-dir>/egress/tddy-tools.mcp.log` and `RUST_LOG` there (default
`info,tddy_tools=debug,tddy_discovery=debug`, overridden by the `mcp_log_level` config or the app's
`--mcp-log-level`). The runner has no such flag. `tddy-tools`' `init_logging()` honors `TDDY_TOOLS_LOG_FILE` (append;
falls back to stderr). When `tddy-tools` refuses to start (unreadable session pointer, CLI parse
error, missing subcommand, runtime failure), the exact reason is logged to `TDDY_TOOLS_LOG_FILE`
under the `tddy_tools::startup` target and printed once to stderr, so a silent log paired with
`Connection closed` always names its cause. The app also maintains a `<session-base>/sessions/latest` symlink to the
newest session dir.

Per-turn subagent logging (`tddy-discovery::subagent`, target `tddy_discovery::subagent`) logs each
turn: request (model, message/tool counts), completion (elapsed, `finish_reason`, content length,
tool-call count), and errors. Combined with the runner's `TDDY_TOOLS_LOG_FILE` wiring, fastcontext's
behavior lands in `<session>/egress/tddy-tools.mcp.log` instead of being invisible.

### Replaced-tool enforcement (defense-in-depth)

Dropping a replaced tool from `--allowedTools` only un-pre-approves it — Claude's native built-in
(`Grep`/`Glob`) and the still-advertised `mcp__tddy-tools__*` form remained reachable via the
permission prompt. Enforcement is now layered:

1. **`--disallowedTools`** (`tddy-sandbox-recipes/src/claude_cli.rs`): `append_claude_mcp_args` also
   emits `--disallowedTools <native>` + `--disallowedTools mcp__tddy-tools__<tool>` for each replaced
   tool, so they are unreachable. The builtin `fastcontext` def's `replaces` includes `SemanticSearch`
   (delegated to fastcontext / disabled for the main agent).
2. **Server-side enforcement** (`tddy-tools` `PermissionServer::new()` in `server.rs`): filters the
   advertised exec catalog by the replaced set
   (`resolve_replaced_tools_for_defs(&subagents_from_env())`) before merging it into the tool router,
   so a replaced tool is not advertised and cannot be invoked at the server — independent of Claude's
   allow/disallow lists. The subagent's own READ/GLOB/GREP loop is a separate in-process path
   (unaffected), so delegation still works.

### Runner `--claude-arg` pass-through

`tddy-sandbox-runner` gained a repeated `--claude-arg` (`allow_hyphen_values`), appended verbatim to
the in-jail `claude` argv **after the fixed flags and before the MCP args** (the MCP block's trailing
`--mcp-config` is variadic and would otherwise swallow a trailing positional prompt). Ignored in
`--pty-command` mode. `SpawnParams` now carries resolved `specialized_defs` + `claude_args` (replaces
the old `SubagentSpawnConfig`; resolution moved to `config.rs`).

### Deferred (Phase 2)

- **Integration/acceptance test** exercising a full sandboxed launch with an inline Ollama def — the
  launcher was verified by a manual full-launch smoke test (config loads → `codebase_mode=managed` →
  inline `fastcontext` activated, end-to-end through a real macOS Seatbelt jail), but the interactive
  terminal-attach path was not exercised in CI and no automated regression test exists. Tracked in
  `docs/dev/TODO.md`.
- A **dedicated feature doc file** for the launcher is not split out separately; this section is the
  home for that knowledge. If it outgrows this file it can be lifted into its own
  `docs/ft/coder/claude-sandbox-launcher.md` later.
