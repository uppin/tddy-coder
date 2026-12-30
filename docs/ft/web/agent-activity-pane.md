# Agent Activity Pane — Real-time view of the agent's tool calls

**Component:** `SessionWithActivitySidebar` + `SessionActivitySidebar` in `packages/tddy-session-web/src/`, wrapping the `SessionMainPane` body (the transcript is a right sidebar since 2026-10-23 — see [§ Right sidebar](#right-sidebar-open-by-default-for-managed-sessions); `AgentActivityOverlay` has no production mount)
**Updated:** 2026-10-23
**Status:** Implemented (single-host; cross-host stream peer-forward is a tracked follow-up — see below). **Evolving** — the overlay body is being replaced by a read-only ACP transcript (see [§ Read-only ACP transcript](#read-only-acp-transcript-evolution)).

## Overview

Every session pane gains a top-right **activity icon** that opens an overlay listing **one-line
records of the agent's own tool calls** (Read, Shell/Bash, Edit, and `tddy-tools` verbs). Each row
expands into a **detail dialog** showing the tool call's **full input and full output** in a
scrollable view. The icon appears **only when the session has at least one recorded tool call**.
Records **stream in real time**, and **newly-arrived activity is flagged** with an unread badge
until the operator opens the overlay. The feature works for **every session type — tool,
cursor-cli, claude-cli, and sandbox**.

## Why

Today the web has no faithful view of what the agent did. The chat shows one-line "activity"
bubbles (title only, no input/output), and the one persisted per-session log (`tool-calls.jsonl`,
surfaced by `ListSessionToolCalls`) records **only human-triggered `ExecuteTool` invocations from
the Inspector — never the agent's own tool loop**. Operators need to see, live, the tool calls the
agent is actually making, with enough detail to debug.

## Data model — a new per-session agent-activity log

The agent's tool calls are captured into a new per-session JSONL log, `agent-activity.jsonl`
(sibling of `tool-calls.jsonl` in the session dir), distinct from the web-invoke log. One record
shape, shared across all hosts (defined once in `tddy-core`):

```
AgentActivityRecord {
  call_id           // stable id correlating the "running" and terminal rows
  tool_name
  input             // full tool input, as structured data (google.protobuf.Value)
  status            // "running" | "completed" | "error"
  result            // full tool output, as structured data; unset on the "running" row
  error_message     // non-empty when status == "error"
  started_unix_ms
  completed_unix_ms // 0 until terminal
  source            // "coder" | "cursor-cli" | "claude-cli" | "sandbox"
}
```

A tool call appends a `running` row when it starts and a terminal (`completed`/`error`) row when
it finishes (append-only keeps the write atomic). The read side **coalesces by `call_id`** (later
row supersedes, first-seen order preserved), then applies a 500-record tail cap. A crash mid-call
leaves a stuck `running` row → the UI shows it as in-progress.

**Structured input/output.** `input` and `result` are carried as **structured**
`google.protobuf.Value` values — the parsed JSON — both on the wire and in the persisted
`agent-activity.jsonl` log, not as opaque JSON strings. `google.protobuf.Value` is the full JSON
superset, so it faithfully carries an object input (`{"command": …}`), a bare-string result (tool
output is often a plain string), an array, a number, a bool, or null. Consumers render the value
directly rather than re-parsing a string. The `running` row leaves `result` unset. One wire-format
caveat: `google.protobuf.Value` numbers are IEEE-754 doubles, so integer tool values beyond 2^53
are represented approximately (inherent to the wire type).

## Capture (one seam per session type)

- **sandbox** — the daemon host-side executor `DaemonToolHandler::execute` appends running/terminal
  rows around `tool_engine::execute_tool_with_env`.
- **claude-cli** — Claude Code `PreToolUse`/`PostToolUse` hooks (via `tddy-tools session-hook`)
  carry `tool_name`/`tool_input`/`tool_response`; the hook POSTs a new `ReportAgentActivity` RPC and
  the daemon pairs Pre→Post per session (no shared id across hook processes).
- **tool / cursor-cli** — the coder presenter appends running/terminal rows as the agent's stream
  parser surfaces tool use + tool result (correlated by the existing `tool_use_id`).

## Streaming design — `StreamSessionActivity`

A **server-streaming** RPC on `activity.ActivityService`
(`packages/tddy-service/proto/activity.proto`, served by the `tddy-session-activity` crate):

```protobuf
message AgentActivityRecord { /* fields above */ }

// Whether the stream replays the persisted history before tailing live records.
enum StreamMode {
  SNAPSHOT_THEN_LIVE = 0;   // default: replay the coalesced history, then tail live records
  LIVE_ONLY          = 1;   // skip the snapshot; deliver only records that arrive after subscribe
}

message StreamSessionActivityRequest {
  string     session_token      = 1;
  string     session_id         = 2;
  string     daemon_instance_id = 3;   // same peer-forward routing as ListSessionToolCalls
  StreamMode mode               = 4;   // snapshot-then-live (default) vs live-only
}

// server-streaming: replays the coalesced history (snapshot) unless mode == LIVE_ONLY, then live deltas.
rpc StreamSessionActivity(StreamSessionActivityRequest) returns (stream AgentActivityRecord);

// unary; claude-cli hook → daemon.
rpc ReportAgentActivity(ReportAgentActivityRequest) returns (ReportAgentActivityResponse);
```

On connect the stream, when `mode == SNAPSHOT_THEN_LIVE` (the default, and the value a proto3
zero-field takes when the client omits it), **replays the coalesced snapshot** (so the
icon/history survive reconnect), then tails live records from an in-process per-session broadcast
hub. When `mode == LIVE_ONLY`, the snapshot replay is skipped entirely and the stream carries only
records that arrive after the subscription is established — a client that already holds the history
(or does not need it) avoids re-downloading up to 500 full records on every re-subscribe. In both
modes each streamed message is a single-tool-call delta. This mirrors the existing snapshot-then-live
`WatchTerminalControl` / `StreamTerminalOutput` pattern and the dual-host `ListSessionToolCalls`
(both daemon and coder participant read/write the same session dir); **both hosts honour `mode`
identically.**

- tool / cursor-cli: served by the **coder participant** over LiveKit while live; daemon over `/rpc`
  serves the file snapshot as fallback.
- claude-cli, sandbox: served by the **daemon** over `/rpc`.

**Shipped limitation:** `StreamSessionActivity` serves **Local** routes and rejects `PeerRoute::Forward`
with `unimplemented` (rather than serving wrong-host data) — `forward_to_peer` is unary-only, so a
streaming peer-forward primitive is a follow-up. Single-host, the common case, works fully.

## Frontend

- `useSessionActivity(sessionId, sessionToken, client, mode?)` — opens `StreamSessionActivity`
  (mirrors `useAgentChat`'s `for await` consumption), coalesces records by `call_id`, exposes
  `records`, `hasActivity`, `unreadCount`, and `markSeen()`. Opening the overlay marks the current
  records seen; records that arrive while the overlay is closed increment `unreadCount`. The
  optional `mode` selects `SNAPSHOT_THEN_LIVE` (default — the overlay keeps this so the list is
  populated on open) or `LIVE_ONLY`; the request always carries an explicit mode.
- `AgentActivityOverlay` — self-contained:
  - **icon button** (`agent-activity-button`, lucide, `variant="ghost"`) — rendered only when
    `hasActivity`; shows an **unread badge** (`agent-activity-unread-badge`) when `unreadCount > 0`.
  - **overlay pane** (`agent-activity-overlay`, mirrors `SessionInspectorDrawer`'s
    `absolute top-0 right-0 z-10`, `data-state` open/closed) — one row per record
    (`agent-activity-row-<callId>`) showing the tool name plus `[running]`/`[error]` markers.
  - **detail dialog** (`agent-activity-detail-dialog`, mirrors `SessionWorkflowFilesModal`:
    `fixed inset-0 z-50`, `role="dialog"`, Escape- and backdrop-close, scrollable `overflow-auto`
    body) — full structured `input` (`agent-activity-detail-input`) and `result`
    (`agent-activity-detail-output`), rendered from the `Value` (pretty-printed JSON).
- Wired into the `SessionMainPane` top bar next to the Inspector toggle, using
  `buildSessionClient() ?? client` (the same client selection the Inspector Tools tab uses).

## Layout

```
┌─ session pane top bar ─────────────────── [◱ activity •] [Inspector] ┐
│                                                                       │
│  (chat / terminal / sandbox view)      ┌─ activity overlay ─────────┐ │
│                                        │ Agent activity        [×]  │ │
│                                        │ ─────────────────────────  │ │
│                                        │ Bash                       │ │
│                                        │ Read                       │ │
│                                        │ Edit            [running]  │ │
│                                        └────────────────────────────┘ │
└───────────────────────────────────────────────────────────────────────┘

  clicking a row →  ┌─ detail dialog (scrollable) ─────────────┐
                    │ Bash                                [×]  │
                    │ Input                                    │
                    │ { "command": "cargo test", … }           │
                    │ Output                                   │
                    │ { "stdout": "…", "exit_code": 0 }         │
                    └──────────────────────────────────────────┘
```

The `•` on the icon is the unread badge. With zero records, no icon renders at all.

## Right sidebar, open by default for managed sessions

The sidebar slot is shared with the session's [work queue sidebar](session-drawer.md#work-queue-sidebar): opening one closes the other.

Since `#project-home` 3/7 the transcript is a **right sidebar** docked beside the session view, not
a top-bar popover. The layout diagram above shows the popover it replaced.

- **Toggle.** The top-bar activity control (`agent-activity-button`, with its unread badge) opens and
  closes the sidebar (`agent-activity-sidebar`). Like the popover's icon, the control — and the
  sidebar — appear only once the session has at least one transcript entry: a managed session with
  no activity yet shows nothing until its first entry arrives, rather than an empty open column.
- **Default.** On selecting a session the sidebar is open when `SessionEntry.managed_codebase` is
  true (`defaultActivitySidebarOpen`) — a managed agent works through `mcp__tddy-tools__*` calls, so
  the transcript is its readable view — and closed otherwise. A toggle applies to that session until
  another is selected; it is not persisted.
- **One transcript per pane.** While the main pane shows the Activities view, neither toggle nor
  sidebar renders. The replay subscription stays open meanwhile (unmounting it would remount the
  session view and cancel an open agent conversation), and activity counted while the Activities
  view is up is marked seen, so it does not reappear as unread.
- **Layout.** Width alone decides: below the `md` breakpoint (`useIsNarrowViewport`) the sidebar is a
  full-width overlay, otherwise a 360px docked column. Touch support does not count, unlike
  `useIsMobile`. The inspector drawer overlays the session view, to the sidebar's left. Opening or
  closing the sidebar never remounts the session view.
- **Same content.** Same `useAcpReplay` source, paging and tool-detail dialog as before.

`managed_codebase` comes from `ListSessions`: a session started in managed-codebase mode records it
in its `.session.yaml` ([remote managed worktree](../daemon/remote-managed-worktree.md)). Sessions
started before that read as not managed.

## Read-only ACP transcript (evolution)

The overlay's flat one-line-per-tool-call list is being replaced by a **read-only, ACP-style
conversation transcript** that interleaves the agent's text output with its tool calls, so an
operator sees *what the agent said and did*, in order — for a **live** session and, equally, a
**completed/dormant** one.

### What changes for the operator

- **Agent text is shown.** The transcript renders the agent's message output (from the persisted
  conversation transcript), not just tool calls. The old list showed tool calls only.
- **Tool calls carry inline detail.** Each tool call reads `Read main.rs L10-49`, `Bash cargo test`,
  `Glob **/*.rs` — the tool name **plus a short, per-tool detail** derived from its input — instead of
  a bare `Read`. A status marker (`running`/`error`) still applies.
- **DEBUG-style elapsed badge.** Each entry shows a colored `+Ns` / `+Nms` chip on its right edge —
  the wall-clock time elapsed since the previous entry — so slow steps stand out. This is computed
  from **real event timestamps** carried on the wire, so it is meaningful for replayed history too.
- **Read-only.** No message input, Send, or clarification controls — this is an inspection view.

### Why a new stream (`StreamAcpReplay`) rather than the existing RPCs

- The **literal ACP RPC** (`AcpService.Session`) is a *bidirectional* stream reachable in the
  browser only over **LiveKit**, which requires a live, attached session process. It has **no
  surface at all for a dormant session**, and even for a live one it forwards only events from
  connect-time (no history replay). It therefore cannot back an inspect-any-session view.
- **`StreamSessionActivity`** carries only tool calls (`agent-activity.jsonl`) — **no agent text** —
  so it cannot show the conversation. It is **kept as-is**, reserved for future *system* session
  messages, and no longer backs this overlay.

So a new **server-streaming** RPC emits **ACP-format frames** (reusing the `SessionUpdate` /
`ToolCall` / `AgentMessageChunk` data model), served over the same **HTTP** transport the overlay
already uses (no LiveKit, no Room), for **any** session:

```protobuf
// server-streaming: replay the session's persisted transcript as ACP session/update frames, then
// (SNAPSHOT_THEN_LIVE) tail the live presenter. Reuses the existing StreamMode enum.
rpc StreamAcpReplay(StreamAcpReplayRequest) returns (stream AcpReplayFrame);

message StreamAcpReplayRequest {
  string     session_token      = 1;
  string     session_id         = 2;
  string     daemon_instance_id = 3;   // same peer-forward routing as StreamSessionActivity
  StreamMode mode               = 4;   // snapshot-then-live (default) vs live-only
}

// The ACP `AcpAgentMessage` (session_update / error) as its protobuf bytes. Bytes keep
// activity.proto self-contained (no cross-package import / codegen); the web decodes them with the
// AcpAgentMessage schema and reuses the live ACP stream's session/update switch.
message AcpReplayFrame { bytes acp_agent_message = 1; }
```

Frames carry a timestamp on the ACP `SessionNotification` wrapper (`timestamp_unix_ms`), leaving the
ACP `SessionUpdate` oneof itself unchanged.

### Persisted ACP transcript — self-contained source of truth (Updated: 2026-07-24)

**The session persists its own ACP-mapped transcript** so the replay is self-contained and does
**not** depend on the coding agent keeping `conversation.jsonl` (that file is written by the agent
CLI and is not a contract we control). A new append-only per-session log, **`acp-transcript.jsonl`**
(sibling of `agent-activity.jsonl` in the session dir), holds one JSON `AcpAgentMessage`
(`session_update` frame) per line, **written at event time** by the same seam that captures
agent activity:

- The presenter maps each `PresenterEvent` through **`tddy-service-replay::convert_acp`** + a persistent
  `OutboundState` (the *same* mapping the live ACP stream uses) and appends the resulting frame,
  **stamped with the real wall-clock `timestamp_unix_ms`**. Because history and live are produced by
  one mapper, a replayed transcript is byte-for-byte what a live viewer would have seen.
- Enriched tool detail (req #1) and the timestamp (req #2) are therefore computed **once, at write
  time** — `raw_input`/`kind`/`title` (tool detail via `tddy-core::stream::claude`) and the event
  timestamp are baked into the persisted frame. Replay does **no** re-derivation and **no** join.

Coverage matches the existing activity-capture seams: **tool / cursor-cli** sessions write the full
transcript (agent text + tool calls) from the coder presenter; **claude-cli / sandbox** write the
tool-call frames the daemon already captures (persisting agent *text* for those hook-driven types is
a follow-up — see Scope).

### Server-side replay (persisted transcript → ACP) (Updated: 2026-08-02)

The replay simply **reads `acp-transcript.jsonl` and re-emits its frames** (snapshot), then tails
live. Since 2026-08-02 the resolved transcript is read once and serves all three transcript modes:
all of it (`SNAPSHOT_THEN_LIVE`), its newest page (`TAIL_THEN_LIVE`, via
`tddy_service_replay::acp_replay::tail_page`), or none of it (`LIVE_ONLY`) — which still reads it, because a
live frame's `seq` is a position in the whole recording and claiming 0 against a transcript of
hundreds is worse than a local file read. `page_before` serves the reverse cursor behind
`GetAcpReplayPage`; both are pure functions over the already-coalesced view, so paging, counting and
snapshot replay agree about what a frame *is*. It no longer parses `conversation.jsonl` or joins `agent-activity.jsonl` for the transcript —
those keep their existing roles. Hosting mirrors `StreamSessionActivity` end-to-end: the **coder
participant** replays the persisted snapshot then tails `presenter_events` (mapped + appended by the
same writer) for a live session; the **daemon** serves snapshot-only from the file for a dormant one
(the `presenter_events: None` path).

### Frontend

- `useAcpReplay({ sessionId, sessionToken, client })` — opens `StreamAcpReplay` over the HTTP client
  (mirrors `useSessionActivity`'s consumption), decodes `session_update` frames with the same switch
  as `useAcpSession`, and produces a richer read-only view model (`from: "user"|"agent"|"goal"|"tool"`,
  optional `tool: { name, detail, status, kind }`, and a real `at` timestamp).
- `AgentChatView` gains a `readOnly` prop: hides the input/Send/clarification UI, renders `tool`
  entries as an enriched card (`«name» «detail»` + status chip), and shows the right-edge `+Ns`
  elapsed badge per entry.
- `AgentActivityOverlay` swaps its data source to `useAcpReplay` and renders `<AgentChatView readOnly>`
  as the panel body (keeping the top-bar icon, unread badge, and open/close behavior).

## Tail-first, auto-scrolling transcript with a reverse cursor (Added: 2026-08-02)

The transcript behaves like a chat log: **it opens at the end, it follows the end, and older history
arrives on demand as the operator scrolls back toward the beginning.** Before this it opened on its
*oldest* entry, never followed live activity, and transferred a session's whole persisted history to
render a screenful of its end.

### Opening and following

- The transcript feed opens in **`TAIL_THEN_LIVE`** with a page size of **100** frames: the newest
  100 persisted frames, in recorded order *within* the page, then the live tail. The viewport lands
  on the newest entry, not on the page's first.
- It is **pinned** while the viewport is within 32 px of the bottom, and opens pinned. While pinned,
  an arriving frame scrolls into view.
- Scrolling up **detaches**. Frames still arrive and still render; the offset does not move. A
  **jump-to-latest** affordance appears carrying the number of entries that arrived since detaching,
  and re-attaches on click; scrolling back to the bottom re-attaches too. The counter counts
  *entries*, not frames — a tool call refined from `running` to `completed` coalesces into the row it
  already had and does not increment it.

### Paging backwards

- Reaching the top of the loaded range (within 64 px) fetches `GetAcpReplayPage(before_seq = cursor)`.
  Exactly one page is in flight at a time.
- The page **prepends** and the cursor moves to its `first_seq`; the offset moves by exactly the
  height the page added, so the entry being read stays under the same pixel.
- A page carrying `at_oldest` closes the range: no further fetch, no returning indicator.
- A failed fetch leaves the range exactly as it was and clears the in-flight flag, so a later scroll
  retries. Nothing fabricated, no partial page, and the range is **not** closed — an empty page means
  "you are at the head", which a failure is not.

### Positions (`seq`)

Every transcript frame carries `seq`, its absolute 0-based position in the resolved transcript. The
first frame of a tail page doubles as the reverse cursor. Both hosts map `tool_call_id → seq`,
pre-seeded from the resolved transcript, because a tool call broadcasts twice (running, then
terminal) but coalesces into one entry — numbering per delivered record would drift one position
ahead per completed call.

One divergence remains: coalescing keeps a call at its *last* record's slot, so a re-read orders tool
rows by completion time while the live tail can only number by first-record time. Two interleaved
calls therefore get swapped positions. Closing it would mean renumbering frames already sent, which
the wire cannot express — a frame carries one immutable `seq`. It does not reach the client: the
cursor comes off the tail page's first frame, and live frames merge by `tool_call_id`.

### The scroll container must declare its own layout

The transcript root, its message list, and every element above them on the chain (the Activities pane
root, the overlay panel) declare `display`/`flex`/`min-height`/`overflow-y` **inline** as well as in
Tailwind. A bounded height that stops one level above the scroll container bounds nothing. This is
not defensive styling — the Cypress component harness loads no stylesheet, so a class-only
declaration leaves the container unscrollable and every follow/paging test vacuous.

`agent-chat-scroll-state` is a hidden mirror of the viewport (`data-pinned`, `data-scroll-top`,
`data-scroll-height`, `data-client-height`) and the declared source of truth for scroll assertions,
so a style change cannot quietly turn one green.

### Interaction with the count feed

Unchanged. `COUNT_THEN_LIVE` still drives `hasActivity`, `countLoaded` and the unread badge at no
transcript cost. The unread **badge** (activity since the overlay was last opened) and the
jump-to-latest **counter** (entries since the viewport detached) answer different questions and are
tracked separately.

### Per-session scroll state

The transcript is keyed by `sessionId` at both call sites. Neither surface is remounted on a session
switch, so without the key a reader scrolled up in one session would land in the next still detached,
have a phantom prepend compensated against the previous transcript's height, and — since entry keys
are scoped by position, which two sessions can share — see a jump-to-latest count from the other
session. Reachable whenever the target session is already cached, which is the documented
switch-back case.

## Persisted, lazily-counted activity (Added: 2026-07-25)

Three refinements to the read-only ACP transcript overlay. They change **how** the overlay loads and
retains its data and **how a tool call's detail is inspected** — the transcript's content and the
capture/persistence seams are unchanged.

### 1. Per-session persistence — activity survives a session switch

Today the overlay's transcript, unread state, and "has activity" flag live in the component-local
`useAcpReplay` hook. `AgentActivityOverlay` is **not** remounted when the operator switches sessions
(it has no React `key`), but the hook's effect is keyed on `sessionId`, so on every switch it
**wipes `messages` and re-opens the stream from scratch** — switching away and back re-downloads the
whole snapshot and loses the unread baseline.

The transcript, activity count, and seen-baseline move out of the hook into a module-level
**`AgentActivityRegistry`** — a per-session in-memory store mirroring the existing
`SessionRuntimeRegistry` (observable store + cached snapshot consumed via `useSyncExternalStore`),
keyed by `sessionId`. Switching to another session and back **reuses the cached per-session state**:
the transcript is not wiped, the snapshot is not re-pulled, and the unread badge survives the switch.
The store is in-memory only (it does not survive a full page reload).

### 2. Lazy, count-first loading — minimal data until the pane is visited

The overlay currently opens the heavy `SNAPSHOT_THEN_LIVE` replay **on mount**, downloading the full
transcript just to decide whether to show its icon. Instead, loading becomes two-phase:

- **`StreamMode.COUNT_THEN_LIVE`** (new enum value on the shared `StreamMode`): the server emits the
  **current activity count** as the first message, then an **updated count as each new entry lands
  live**. The count is the number of **coalesced** entries the pane renders — one per agent-text
  frame plus one per **distinct tool call** (a tool call persists a `running` then a terminal frame
  under the same `call_id`, and both hosts count it once, tracking seen `call_id`s) — so the badge
  matches the visible rows rather than the raw frame count. It carries **no transcript payload**.
  This is the "minimal activity data" that drives the icon and unread badge cheaply.
- `AcpReplayFrame` gains a `uint64 activity_count` field, set **only** in `COUNT_THEN_LIVE` frames
  (`acp_agent_message` stays empty). This is an **additive, non-breaking** wire change — the two
  existing modes still carry `acp_agent_message` and never set `activity_count`.
- While a session is focused, the overlay opens **`COUNT_THEN_LIVE`**: the icon appears once the count
  is > 0, and live increments raise the count. The **full snapshot** (`SNAPSHOT_THEN_LIVE`) is pulled
  **lazily only when the overlay is first opened** ("visited once") — and, because it is cached in the
  registry, only once per session for the pane's lifetime.
- **Unread** = `count − seen-count-at-last-open`. On open the current count is marked seen (badge
  clears); frames arriving afterward re-raise it. The **first** broadcast count is displayed as the
  initial unread total, then incremented — exactly as required.
- Both hosts honour `COUNT_THEN_LIVE` identically: the **coder participant** counts the persisted
  frames then tails `presenter_events` (each append raises the count) for a live session; the
  **daemon** serves the current file line-count for a dormant one (no live tail).

### 3. Tool-call detail dialog — prettified, color-highlighted JSON

Clicking a **tool-call** entry in the transcript opens a detail dialog
(`agent-activity-detail-dialog`, reusing the modal chrome established for `SessionWorkflowFilesModal`:
`fixed inset-0 z-50`, `role="dialog"`, Escape- and backdrop-close, scrollable body) showing the tool
call's **`raw_input`** (`agent-activity-detail-input`) and **`raw_output`**
(`agent-activity-detail-output`) as **prettified, syntax-highlighted JSON** — rendered with the
existing Prism `SyntaxHighlighter` (`language="json"`, the same component that backs the worktree code
preview), so no new dependency is added. Only tool-call entries are clickable; agent-text, user, and
goal bubbles stay non-interactive.

The payload source is described in [§4 Lazy tool bodies](#4-lazy-tool-bodies--fetch-on-click-added-2026-07-25):
it is **fetched on click**, not carried on the streamed frame.

### 4. Lazy tool bodies — fetch on click (Added: 2026-07-25)

The `StreamAcpReplay` transcript no longer inlines a tool call's `raw_input`/`raw_output` — the
server strips them from every `SNAPSHOT_THEN_LIVE`/`LIVE_ONLY` frame (keeping `title`/`kind`/
`status`/`tool_call_id`) and serves them on demand via a new unary **`GetAcpToolCallDetail`**
(Rust side shipped in [acp-replay-lazy-tool-bodies.md](../coder/acp-replay-lazy-tool-bodies.md)).
This section covers the **web adoption** of that lookup.

- **The stream is no longer the detail source of truth.** `useAcpReplay` stops copying
  `raw_input`/`raw_output` off the streamed `ToolCall` (they arrive empty now); instead it carries
  the frame's **`tool_call_id`** onto the tool `ChatMessage` so the detail dialog knows which call to
  fetch. The transcript stays fully renderable from the body-less stream (title + status).
- **The detail dialog fetches on open.** Clicking a tool-call entry opens
  `AgentActivityDetailDialog`, which calls `GetAcpToolCallDetail({ sessionToken, sessionId,
  daemonInstanceId: "", toolCallId })` for that one call (see
  [§ Rendering an unanswered lookup](#rendering-an-unanswered-lookup-updated-2026-07-26) for the
  states it renders).
- **Bodies are cached per `(sessionId, toolCallId)`** in the `AgentActivityRegistry`, alongside the
  transcript and count. Re-opening the same tool call — even after a session switch and back — reads
  the cached body instead of re-fetching; a call in flight is not fetched twice. A **failed** lookup
  is not cached, so re-opening the row retries. A call whose status is still **`running`** is neither
  cached nor served from cache: its output can still arrive, and a cached partial body would stay
  stale for the rest of the page's life. The cache is in-memory only (does not survive a full page
  reload), matching the rest of the registry.

Because the wire change is additive (a new RPC; the streamed frame simply omits two optional fields),
nothing else in the transcript path changes: frames still decode with the `AcpAgentMessage` schema,
and the count/snapshot/live-tail behavior is untouched.

### Rendering an unanswered lookup (Updated: 2026-07-26)

Both response fields are `optional`, so a resolved lookup may legitimately carry **neither, either, or
both** bodies — an absent body is a *success*, not an error. Together with an entry that never carried a
`tool_call_id`, that gives several distinct ways for a dialog to have nothing to show, and each is
rendered distinctly rather than collapsed into one blank panel:

| Condition | Rendering |
|---|---|
| Lookup in flight | An `animate-pulse` **skeleton** (`agent-activity-detail-skeleton`, `role="status"`) standing in for each JSON block, occupying the shape of the block it replaces — a muted text line was rejected because it does not convey where content will appear |
| Resolved | The prettified, Prism-highlighted JSON, as §3 describes |
| `raw_input` absent | `agent-activity-detail-no-input` — "No input recorded for this tool call." An **empty highlighted block** is never rendered in its place: that reads as "the input was empty", a claim the response does not make |
| `raw_output` absent | `agent-activity-detail-no-output` — "No output yet — tool call still running." for a **running** call, "No output recorded for this tool call." for a settled one. The Output heading is **always** shown; it never silently disappears |
| Lookup failed | `agent-activity-detail-error` (`role="alert"`) — "Could not load tool call details." |
| Host knows no such call (`NOT_FOUND`) | Same element — "This tool call is not in the session transcript." The Rust side goes out of its way to distinguish an unknown id from a call with no output, so the web keeps that signal instead of discarding it |
| Entry carried no `tool_call_id` | Same element — "This activity entry has no tool call id, so its input and output are unavailable." **No request is issued**: nothing was ever asked, so borrowing `NOT_FOUND`'s wording (which asserts the host looked) would be a lie |

Error text is **curated per cause**, never the raw transport message — an operator should not be shown
`[unavailable] replay host unreachable`.

The cache is read **during render** (a `useMemo` keyed on the lookup's identity, not an effect), so
re-opening a cached row paints its JSON on the first frame with no skeleton flash. Keyed on the lookup
rather than evaluated once per mount, it also means a dialog that stays mounted while the operator
switches rows cannot show the previous row's bodies.

## A subagent conversation is one bubble (Added: 2026-10-24)

The main agent's `subagent_*` calls for one conversation (`new_session`, `prompt`, `await`,
`resume`, `cancel`) fold into **one bubble** in the session's transcript, keyed by the conversation.
Clicking it opens **the conversation itself**.

### The bubble

- Folded **server-side** in `frame_for_agent_activity`: a `subagent_*` hook record carrying a
  `sessionId` becomes one ACP tool-call frame with `tool_call_id = "subagent:<conversation id>"`
  (`SUBAGENT_TOOL_CALL_PREFIX`), so the web stays a pure projection (stream frames are body-stripped
  and the web never sees `sessionId`).
- Title: `<agent id> · <first prompt summary>` (first line, capped at 80 characters). The label is the
  agent id, since `AgentActivityRecord` carries no label.
- Status follows the last call: `subagent_prompt`/`await` running → in progress,
  `permission_requested` → pending ("waiting for permission"), end/cancel → completed, error → failed.
  A conversation whose turn waits on a request the main agent handed to the user reads
  `awaiting_user` ("waiting for you") — see
  [The user answers a deferred permission request](#the-user-answers-a-deferred-permission-request-added-2026-10-25).
- The web projects it as `ChatMessage.from: "subagent"` (`data-message-kind="subagent"`), clickable in
  `AgentTranscriptView` via `onSubagentClick`.

### The conversation dialog

`SubagentConversationDialog` hosts `useAcpReplay({ sessionId, conversationId })` in the pane's
read-only `AgentChatView`: live while the conversation runs, older turns paged in, each tool call
opening `AgentActivityDetailDialog` with the conversation's id. `useAcpReplay`,
`useAcpToolCallDetail` and `agentActivityRegistry` are keyed by `(sessionId, conversationId)`.
A conversation that recorded nothing (an in-jail loop) shows `subagent-conversation-not-recorded`
instead of a transcript — told apart by the replay's `NOT_FOUND`, not by a field on the bubble.

### Recording and replay

- Every **daemon-run** conversation keeps its own transcript at
  `<session dir>/conversations/<conversation id>/acp-transcript.jsonl`: the prompt
  (`user_message_chunk`), streamed text, tool calls and updates, the pending permission request and
  the stop reason.
- A streaming coding agent's updates are appended **as they arrive** (a recorder task on the
  session's `updates()` broadcast) and published on a per-conversation live channel
  (`ConversationFrames`). A model loop is recorded whole at turn end, through the same writer.
- A turn that cannot be recorded **fails** and delivers no answer.
- `StreamAcpReplay`, `GetAcpReplayPage` and `GetAcpToolCallDetail` take an optional
  `conversation_id`; with it they serve that conversation's transcript with the same modes, paging and
  lazy bodies, and a conversation-addressed stream tails the live channel (`COUNT_THEN_LIVE` returns
  the count and does not tail). A host that records no conversations (`tddy-coder`) answers
  `NOT_FOUND` naming the conversation.

### Known limits

- In-jail conversations are not recorded.
- A bubble first seen live keeps its opening call's title (the agent only) until reload.
- `AgentActivityOverlay` does not pass `onSubagentClick`, so subagent entries are inert there
  (it has no production mount — `docs/dev/todo/2026-10-23-agent-activity-overlay-has-no-production-mount.md`).
- Live positions equal the append count; they align with replay positions unless one conversation
  sends two `tool_call` frames with the same id. A recorder more than 1024 updates behind fails the turn.

## The user answers a deferred permission request (Added: 2026-10-25)

A coding subagent's permission request is the main agent's to answer
([managed-codebase subagents](../coder/managed-codebase-subagents.md#a-coding-subagents-permission-request-is-the-callers-to-answer)).
The main agent may instead **hand it to the user**: the request then shows in the subagent's
conversation dialog with its options as buttons, the user's choice is delivered to the subagent, and
the main agent collects the rest of the turn with `subagent_await`. Buttons appear only after the main
agent defers, so the decision stays the main agent's unless it gives it away.

### Deferring

- `subagent_resume { sessionId, deferPermissionToUser: "<requestId>" }` names the pending request
  (`permissionRequest.requestId` from the yielded turn). It returns
  `{ responseId, pending: true, awaitingUser: true }`; `subagent_await { responseId }` reports
  `awaitingUser: true` while the user has not answered, then the continuation. `awaitingUser` stays
  true until the turn ends, including the moment between the user's answer and the continuation.
- `deferPermissionToUser` together with `permission` is refused, naming both. A deferral naming a
  request that is not the pending one is refused, naming the pending one.
- Over the wire the deferral is `ResumeAgentConversationRequest.defer_permission_to_user` (field 11,
  `optional string`).

### The first answer wins

- The main agent may still answer a request it deferred (`subagent_resume` with `permission`). Its
  answer is **not queued** behind the deferred turn, which holds the conversation until the request is
  answered: the answer is delivered at once through the conversation's answering handle, and that
  call is refused with `FAILED_PRECONDITION` saying so — "the turn holding it carries on, and its
  outcome goes to the call that deferred the request."
- Whichever answer reaches the parked request first is delivered; a later one is refused naming who
  answered (`already answered by alice`, `already answered by the main agent`).

### The answer route — `AnswerAgentPermission`

`SessionAgentService.AnswerAgentPermission { session_token, session_id, daemon_instance_id,
conversation_id, request_id, option_id | cancelled } → { answered_by }`, routed on
`daemon_instance_id` like the service's other calls.

- Authenticated first (`UNAUTHENTICATED` otherwise), and answered under the caller's GitHub login.
- **The session agent's own token is refused** (`PERMISSION_DENIED`), before anything is routed or
  forwarded: the main agent answers through `subagent_resume`, never as the user.
- The conversation must be open on the session the request names — otherwise `NOT_FOUND` naming it.
  A conversation id is host-wide, so an id another session opened is not held here.
- Only a request the main agent **deferred** may be answered here (`FAILED_PRECONDITION` otherwise):
  a request the main agent keeps is its own to answer.
- A conversation whose turn loop runs on another daemon is answered there:
  `AgentConversationPeers::answer_permission` forwards it to the owning daemon, and the owner's answer
  or refusal is returned as it is.
- The answer reaches the parked request through the handle captured when the conversation opened
  (`SubagentSession::permission_answerer`), not through the conversation's lock, so it is delivered
  while the deferred turn is still waiting on it.

### Cancelling a conversation that holds a deferred request

`CancelAgentConversation` records the pending request as **answered by whoever cancelled** before it
interrupts the turn. The daemon derives that actor from the caller's token — a request carries no
actor (`cancelled_by`, field 5, is reserved): a token minted for the session's agent carries the agent
principal ([session tokens](../../../packages/tddy-github/docs/session-token.md)) and is recorded as
`main-agent`; any other authenticated token is recorded under its login. A reopened dialog then shows
"Cancelled by <actor>" with no options, and `AnswerAgentPermission` answers `NOT_FOUND`, since the
conversation is closed. A coding agent's `subagent_cancel` (`keep_conversation`) records the request
the same way, then cancels only the turn: the conversation stays open, with no request pending, so an
answer to the cancelled one is refused. The web's cancel sends no actor; with no one signed in it is refused and sends
nothing.

### Transcript and status

- The pending request is recorded in the conversation's transcript as a `tool_call` with id
  `permission:<requestId>`, whose input names the options and `deferredToUser`. Its answer is written
  as a **completed** `tool_call` under the same id — the web keeps the latest `tool_call` of an id and
  ignores `tool_call_update` — with raw output `{ answeredBy, optionId }` or
  `{ answeredBy, cancelled: true }`. `answeredBy` is the user's login, or `main-agent`.
- While a deferred turn waits, the daemon writes **one status row per conversation** into the session's
  activity log: call id `subagent-conversation:<conversation id>`, tool name `subagent_conversation`,
  `source = "subagent-status"`, running with `{ awaitingUser: true }` when the deferral is accepted, running without it once the
  answer is delivered, completed at turn end. The fold lets a running row decide the bubble's status;
  once it is completed, the newest row by time decides. Only a deferred request folds to
  `awaiting_user`; a request the main agent must answer reads in progress.
- Each row is appended to the log and then **published on the daemon's activity hub**, the path
  `ReportAgentActivity` takes, so a client following `StreamSessionActivity` live sees "waiting for
  you" at once. The fold reads a record as a status row by its `source`, not its tool name — an
  agent's own tool could be named `subagent_conversation` — and any other reader of raw activity tells
  a status row from the agent's calls the same way.

### In the conversation dialog

`SubagentConversationDialog` lists the transcript's permission requests
(`subagent-permission-requests`), each a `PermissionRequestEntry` (`permission-request`): the tool
call's title and, for a deferred request not yet answered, one button per option
(`permission-option-<optionId>`). Choosing one sends `AnswerAgentPermission` through
`useAnswerAgentPermission`, addressed to the **roster half** that holds the conversation
(`rosterHalfOf(session)` — that half's session id and daemon), and the entry records the choice
(`permission-answered`: "Answered by <login>"). An entry the transcript records as answered or
cancelled offers no options again. A request not deferred to the user shows no buttons. When the
owning daemon is unknown the entry says it cannot be answered (`permission-cannot-answer`).

### Known limits

- The raw activity pane shows status rows like any other record; whether it should hide
  `source = "subagent-status"` rows is not decided.
- A refused deferral shows running-with-awaiting for a moment, then completed.
- No notification (Telegram, desktop) for a deferred request, and no answering from the Agents tab.
- Proven over a stub coding agent and in-memory backends; no test runs two real daemons for the
  forwarded answer.

## Scope

- **In scope:** the `agent-activity.jsonl` log + shared `AgentActivityRecord` (in `tddy-core`);
  capture seams for all four session types; `StreamSessionActivity` + `ReportAgentActivity` RPCs and
  their daemon + coder-participant hosts; the `AgentActivityOverlay` UI (icon, overlay, detail
  dialog, unread badge) wired into `SessionMainPane`. Also: the `StreamMode` request flag
  (snapshot-then-live vs live-only), honoured by both hosts; structured `google.protobuf.Value`
  `input`/`result` on the wire, in the persisted log, and in the web detail dialog.
- **In scope (Added: 2026-07-24):** the persisted **`acp-transcript.jsonl`** log (append-only,
  event-time ACP frames with real timestamps) as the self-contained source of truth for the
  transcript; the write-time ACP mapping at the coder presenter seam (tool / cursor-cli); the
  `StreamAcpReplay` RPC reading it (daemon snapshot-only + coder live-tail).
- **In scope (Added: 2026-07-25):** the `AgentActivityRegistry` per-session in-memory store (activity
  survives a session switch); the `StreamMode.COUNT_THEN_LIVE` count-first mode + `AcpReplayFrame`
  `activity_count` field, honoured by both hosts; the overlay's lazy snapshot pull (full transcript
  only on first open, cached per session); the tool-call **detail dialog** with color-highlighted
  `raw_input`/`raw_output` JSON, and carrying `raw_output` on the persisted tool frame.
- **In scope (Added: 2026-07-25, web adoption of lazy bodies):** `useAcpReplay` carries the streamed
  tool call's `tool_call_id` (not its now-stripped body) onto the tool `ChatMessage`; the detail
  dialog fetches the clicked call's `raw_input`/`raw_output` via `GetAcpToolCallDetail`, showing a
  loading state while in flight and an error state on failure; bodies are cached per
  `(sessionId, callId)` in the `AgentActivityRegistry` (in-memory, retry-on-error). Regenerated
  TypeScript (`packages/tddy-web/src/gen/activity_pb.ts`) for the new RPC.
- **In scope (Added: 2026-07-26):** distinct rendering for every way a lookup can end without bodies —
  skeleton while in flight, stated-absent `raw_input`/`raw_output` (worded apart for a running vs a
  settled call), and curated error text separating a failed lookup, an unknown `tool_call_id`, and an
  entry that never carried one (which issues **no request**); a render-time cache read so a cached row
  never flashes a skeleton; running calls excluded from the body cache in both directions.
- **In scope (Added: 2026-10-24):** one bubble per subagent conversation, the conversation dialog, the
  per-conversation transcript and the `conversation_id` axis on the three replay requests.
- **In scope (Added: 2026-10-25):** the main agent handing a subagent's permission request to the
  user (`deferPermissionToUser`), `AnswerAgentPermission` with its owner forward, the answer entry in
  the conversation dialog, the `awaiting_user` bubble status, and cancels recorded under the actor the
  token names.
- **Out of scope (Added: 2026-10-24):** recording in-jail conversations; the operator's Agents-tab
  conversation tabs. **(Added: 2026-10-25):** notifications for a deferred request; answering one from
  the Agents tab.
- **Out of scope (Added: 2026-07-26):** a retry **affordance** on a failed lookup (closing and
  reopening the row already retries); a per-session cap on cached bodies (the `MAX_SESSIONS` session
  LRU is the only bound); prefetching bodies for rows the operator has not opened.
- **Out of scope (Added: 2026-07-25):** persisting the activity registry across a full page reload
  (in-memory only); a detail dialog for non-tool entries (agent text / user / goal stay
  non-interactive); back-pressure/debouncing of the live count stream.
- **Out of scope (Added: 2026-07-24):** persisting agent **text** frames for the hook-driven
  **claude-cli / sandbox** session types (they persist tool-call frames only; agent-text capture for
  those is a follow-up); a retention/size cap on `acp-transcript.jsonl` (tracked with the
  `agent-activity.jsonl` cap in `docs/dev/TODO.md`).
- **Out of scope:** persisted-log row-size/result truncation cap (tracked in `docs/dev/TODO.md`);
  a plain `ListSessionAgentActivity` unary (add only if the stream proves heavy); filtering/search
  within the activity list; cross-session activity aggregation; splitting/chunking a single
  oversized record across multiple stream messages; changing the `ReportAgentActivity` write-side
  request to structured input/output (the hook keeps sending strings; the server parses them into
  the structured record). No cross-host stream peer-forward (still the tracked follow-up).
