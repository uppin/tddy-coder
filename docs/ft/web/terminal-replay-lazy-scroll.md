# Terminal Replay — Lazy Scroll-up History (Viewport Integration)

> **Status:** Amendment — adds the viewport integration that consumes the
> `GetTerminalHistory` RPC shipped in the *Terminal Replay & PTY-over-RPC Unification*
> changeset. The backend, proto, and client primitive (`TerminalHistoryForwardLoader`) already
> exist; this doc defines the user-facing scroll-up behavior and the shared terminal
> component ownership model.
>
> **Live terminal scrollback policy:** the live terminal keeps 10,000 lines of normal-screen
> scrollback (`LIVE_SCROLLBACK`), so the wheel scrolls live output natively while it keeps streaming
> in; a viewport scrolled up into that scrollback stays put while output arrives, and a
> "Jump to live ↓" pill returns it to the bottom (typing does the same). The alternate screen never
> accumulates scrollback — xterm.js never pushes alternate-screen content there — and the agent runs
> on the alternate screen, which is what retires the old duplicate-pane mitigation
> (`scrollback: 0`): the TUIs whose repaints caused it (Claude, tmux, vim) are all alternate-screen
> programs. Inline normal-screen TUIs may leave duplicate frames in the scrollback; that is
> accepted. Older history is still loaded into the page terminal on the manual toggle. The page terminal exposes a
> native `Scrollbar { total, offset, len }` as the single source of truth for viewport position
> (same coordinate space as `scrollToLine`). Mouse tracking (DEC 1006) gates the wheel to the TUI.
>
> **Manual history toggle (amended 2026-10-09):** the wheel no longer switches panes in either
> direction. Entering history is the "Load earlier output" / "View history" affordance and leaving
> it is "Back to live" — a wheel-up on the live pane, or a wheel-down at the bottom of the page
> pane, stays where it is. The page (history) pane renders in a **greyish color scheme** (grey
> theme plus a grayscale filter that also desaturates the replayed output's own colors), so
> history never reads as the live terminal.
>
> **Reconnect shows the current screen:** every host terminal stream — first connect, reconnect,
> remount — opens bidi `StreamSessionTerminalIO` with `mode = SNAPSHOT`. The host answers with one
> repaint of the visible screen, then only later output with contiguous offsets, so the web terminal
> does not resume by byte offset (`TAIL` / `FROM_OFFSET` remain for non-web clients). The snapshot's
> `endOffset` is the history anchor. A transient transport blip (null client) does not evict the
> runtime — the terminal stays mounted and re-opens with a snapshot when a non-null client returns.
>
> **Scrollback is offered on every wire.** The terminal asks its feed
> (`feedSupportsHistory`), not the transport, so a session carried over its own LiveKit room
> scrolls back exactly as a host-served one does. Its room serves the PTY and nothing else, so its
> history is fetched from the **host daemon** that holds the capture ring. Because
> `terminal.TerminalOutput` carries no offsets, that fill runs **unanchored**: it pages to the
> capture tip and ends on the first chunk reporting `atEnd`, rather than filling toward an anchor
> taken from an initial replay frame. See
> [the session terminal](../../../packages/tddy-terminal-web/docs/terminal-session.md).
>
> **Status history:** the earlier "terminal-native-scrolling" amendment raised the live terminal
> to `scrollback > 0`; that was reverted (it reintroduced duplicate-pane accumulation and
> surfaced a blank-page-after-reconnect bug). The duplicate-pane mitigation kept the live terminal
> at `scrollback: 0` until 2026-12-12, when the live scrollback change restored a bounded native
> scrollback (10,000 lines) — the alternate screen, which the agent and the pane-duplicating TUIs
> run on, never accumulates it. The
> native `Scrollbar` and mouse-tracking gating from that amendment are retained.
>
> **Related docs:**
> - [web-terminal.md](web-terminal.md) — the terminal surface this builds on.
> - [enqueued-input-overlay.md](enqueued-input-overlay.md) — the other consumer of the terminal
>   stream's frames (ACK frames).
> - [terminal-sessions.md (daemon)](../daemon/terminal-sessions.md#lazy-replay--scroll-up-history-added-2026-07-28)
>   — the wire contract this consumes.

## Summary

When a user opens (or reconnects to) a terminal session, the daemon sends the **current last
frame first** and then tails live output. Older output is **not** replayed eagerly. The user
reaches earlier output by **scrolling up**: the shared terminal component **overlays a
second, read-only older-history terminal behind the live one** and **progressively
fills it forward** from offset `0` toward the **current live tip** via `GetTerminalHistory`,
appending one chunk at a time until the tip is reached. (The fill is bounded by the *current* tip,
not the stale anchor captured at open time, so a capture ring that has since evicted the original
anchor still returns its retained `[start_offset, tip]` range rather than an empty one.) While the
fill runs, a **loading indicator** is shown over the foreground terminal; once the fill completes,
the two terminals **switch places** — the older-history terminal becomes the foreground
(scrollable through the retained capture), and the live terminal keeps streaming underneath.

This is a **progressive, append-only** fill — no resets, no prepend. The overlay is split
across two terminal instances only because the emulator (xterm.js) has no "insert at top of
scrollback" API (a single terminal cannot lazily prepend older history above already-written content). The
**live terminal is the active screen**: it carries a bounded normal-screen scrollback
(`LIVE_SCROLLBACK`, 10,000 lines) and is pinned to the live tip until the operator scrolls up. The
duplicate-pane bug (periodic
full-screen status-bar re-renders accumulating as duplicate panes) cannot come from the alternate
screen — xterm.js never pushes alternate-screen content into scrollback, and the TUIs that caused
it run there; inline normal-screen TUIs may leave duplicate frames in the scrollback, which is
accepted. The **page terminal is the older PageList history view**: it carries a large
`scrollback` and accumulates the forward-filled pre-connect capture, so the user scrolls through
the retained history with the terminal's own viewport. The page terminal exposes a native
`Scrollbar { total, offset, len }` (the same coordinate space as `scrollToLine`) as the single
source of truth for its viewport position. "Back to live" swaps back to the live terminal, which has stayed current underneath.

A viewport scrolled up into the live scrollback stays put while output arrives; typing returns it
to the bottom (xterm's scroll-on-keystroke), as does the "Jump to live ↓" pill
(`useLiveViewportFollow` + `JumpToLivePill`). When the TUI has enabled **mouse tracking**
(DEC 1006), xterm.js reports the wheel to the
TUI itself (SGR button 64/65, one report per wheel step) — matching native ghostty's
`isMouseReporting` gate.

### The viewport survives a reconnect and a reload

Where the viewer was reading — the foreground pane and the distance in lines from that pane's
newest end — is persisted per `sessionId/terminalId` in `sessionStorage` (per-tab: it survives a
reload, dies with the tab) by `lib/terminalViewportPersistence.ts`, and kept current on every
viewport move and pane swap. On the open of a fresh page or a re-opened stream, the terminal
restores it: a viewer who was following the tip lands live at the bottom as before and nothing is
fetched; a viewer who was scrolled up — on live or in history — gets the forward fill run for them
and lands in the history page at the remembered distance from its newest end (after a snapshot
repaint the pre-reconnect live scrollback no longer exists in the live engine; the page is the
surface that holds those lines, and its grey scheme makes the switch visible). A failed or empty
fill never swaps to a blank page: the viewer stays on live and the "Load earlier output"
affordance remains. A distance from the end, not an absolute line, is what is remembered: the
snapshot repaint and ring eviction move absolute line numbers, and new output arriving during the
outage shifts the restored position by that output — that is what "where I was relative to the
end" means.

The `GrpcSessionTerminal → onRegisterLoadOlderHistory` indirection is removed; the shared terminal
component owns the scroll-up flow end-to-end, including the double-buffer paging.

## Background

`TerminalView` (the shared renderer) was constructed with `scrollback: 0` when the lazy-replay
integration was planned, so there was no native scrollback to scroll through. That was deliberate
then: a non-zero scrollback reintroduced a
duplicate-pane bug — periodic full-screen status-bar re-renders accumulate as duplicate panes in
the scrollback. The lazy-replay changeset added the `GetTerminalHistory` RPC and a client
primitive but left the viewport integration undone.

The live terminal stayed at `scrollback: 0` while that mitigation held: it was always pinned to
the live tip, and
the manual history toggle loaded the older-history page terminal. Neither primary-screen nor
alternate-screen (DEC 1049) repaints could
accumulate as duplicate panes — stricter than native ghostty (whose primary screen has
scrollback). The live-scrollback change (2026-12-12) retired the mitigation: the agent and the
pane-duplicating TUIs run on the alternate screen, which xterm.js never pushes into scrollback, so
the live terminal now keeps 10,000 normal-screen scrollback lines and the wheel scrolls them; see
Decisions.

The emulator exposes a native `scrollback` option plus viewport APIs (`buffer.active.viewportY`
and `baseY`, `scrollLines`, `scrollToTop`, `scrollToBottom`, `scrollToLine`,
`buffer.active.length`), but it has **no "insert at top of scrollback" / prepend API** —
`write()` only appends and `reset()` clears the whole buffer. A reset+replay of the *live*
terminal would also reintroduce the duplicate-pane bug if the replayed range includes primary-
screen TUI repaints.

The progressive forward-fill design sidesteps both constraints: older bytes are appended
**forward** to a **separate** older-history "page" terminal (which is read-only and never
receives the live TUI re-paints that cause duplicates), while the live terminal keeps its own
bounded scrollback and stays pinned to the tip. The two terminals **overlay one another**
in the same rect and **switch places** (foreground/background) when the fill completes, so the
user sees a single seamless terminal surface rather than a split pane.

## Scope

### In scope

- `TerminalView` gains a `scrollback` prop (default `0`) and imperative handle methods
  `scrollToTop()`, `scrollToBottom()`, and `isPinnedToBottom()` so the gRPC wrapper can detect the
  scroll-up-on-live / scroll-down-on-page gestures without reaching into emulator internals.
  A `testId` prop lets the two overlaid instances be targeted separately in tests. The handle also
  exposes `scrollToLine(line)`, `scrollLines(amount)`, `getScrollbackLength()`, and a native
  `getScrollbar()` returning `{ total, offset, len }` (the single source of truth for viewport
  position, same coordinate space as `scrollToLine`): `total = getScrollbackLength() + rows`,
  `offset` = the viewport's first line counted from the top (`getViewportTop()`, clamped to
  `[0, getScrollbackLength()]`), `len = rows`.
- `TerminalSession` (the one terminal component) **owns the scroll-up history flow**: it renders
  **two overlaid terminals** sharing one rect — a live terminal (`LIVE_SCROLLBACK`,
  the active screen, pinned to the live tip until scrolled up) and an older-history "page" terminal
  (`scrollback > 0`, read-only). It captures the absolute `endOffset` anchor from the
  snapshot frame that opens the stream (its `atOldest` flag gates the affordance), detects the
  user's request for earlier output, and **progressively fills the page terminal forward in the
  background** from offset `0` toward the **current live tip** via a `historyFetcher` prop (one
  `GetTerminalHistory`-shaped call per chunk, advancing `fromOffset` to each chunk's `endOffset`,
  until a chunk arrives with `atEnd = true`). The upper bound is the *current* cumulative output
  offset at fill time, not the stale anchor — so after a reconnect (or any output that evicts the
  original anchor from the capture ring) the fill still returns the retained `[start_offset, tip]`
  range instead of an empty one. A **loading indicator** is shown while filling; once the fill
  completes (and only if it actually wrote history) the page terminal **swaps to the foreground**
  (landed at its bottom = the newest pre-tip line, seamless). A failed or empty fill stays on the
  live pane (no blank page). No resets; the live terminal keeps appending live bytes throughout and
  keeps streaming underneath, so swapping back is instant and current.
- **Live terminal scrollback policy:** the live terminal carries a bounded normal-screen
  scrollback (`LIVE_SCROLLBACK`, 10,000 lines) and is pinned to the live tip until the operator
  scrolls up into it. The alternate screen never accumulates scrollback, so the TUIs whose
  repaints caused the duplicate-pane bug cannot leave panes behind; inline normal-screen TUIs
  may, which is accepted.
- **No wheel-driven pane switch:** the wheel never swaps panes. A wheel-up on the live pane does
  not start the fill or swap to the page pane, and a wheel-down at the bottom of the page pane does
  not swap back — the affordances below are the only toggle.
- **Mouse-tracking gating:** when the TUI has enabled mouse tracking (DEC 1006), xterm.js reports
  the wheel to the TUI itself (SGR button 64/65) — matching native ghostty's `isMouseReporting`
  gate. Without tracking, the alternate screen gets Up/Down arrow keys and the normal screen
  scrolls the pane's own scrollback.
- **Touch (mobile) is gated the same three ways.** A one-finger drag decides at `touchstart`, per
  line of finger travel: a **mouse-tracking** TUI is sent an SGR wheel report (button 64/65) at the
  touch point; the **alternate screen** (DEC 1049) without tracking is sent the arrow key xterm.js
  sends for a wheel step there; only the **normal screen** scrolls the pane's own
  scrollback. Neither TUI route reaches the forward-fill, so a full-screen TUI such as the Claude
  CLI scrolls its own content on mobile exactly as it does on desktop, rather than the drag being
  spent on the live pane's (empty) scrollback.
- A **"Load earlier output" affordance** (`data-testid="load-earlier-history"`) renders on the
  live pane while older history is available and not yet filled. Activating it starts the
  background fill. After the first fill, the live pane shows a **"View history"** affordance
  (`data-testid="view-history"`) instead, which swaps to the page pane instantly (no re-fetch).
  The page pane shows a **"Back to live"** affordance (`data-testid="back-to-live"`).
- **Neither "Load earlier output" nor "View history" is offered while the live terminal's program
  owns navigation** — it is on the alternate screen (DEC `1049` / `1047` / `47`) or tracks the mouse
  (DEC `1000` / `1002` / `1003`). Such a TUI (the Claude CLI's fullscreen renderer, a pager) scrolls
  its own output, and its alternate-screen repaints never become scrollback, so the history replay
  would hold frames rather than a transcript. The offer returns once the program gives both up.
  Mouse tracking counts on its own because a legacy-replay reattach learns it from the replayed mode
  prologue, which does not carry the alternate screen (a snapshot carries both). "Back to live" is
  never withheld.
- The **page pane renders in a greyish history color scheme** (`data-color-scheme="history"`): a
  grey theme on the page terminal plus a `grayscale` CSS filter on the pane, which also
  desaturates SGR-palette and truecolor output that a theme alone cannot reach.
- `GrpcSessionTerminal` builds the `historyFetcher` from its `Client<TerminalSessionService>` +
  session ids and passes it (plus the full `SessionTerminalOutput` frames carrying the offset
  metadata) into the `TerminalFeed` the component reads. There is no `onRegisterLoadOlderHistory` prop.
- **Snapshot on every open:** `GrpcSessionTerminal` and `openDaemonTerminalFeed` open bidi
  `StreamSessionTerminalIO` with `mode = SNAPSHOT` on every open. The first frame is a snapshot
  (`snapshot = true`, one repaint beginning with RIS, `endOffset` = its sequence point) written into
  the live terminal as-is; every later frame carries `startOffset` / `endOffset`, the first starting
  at the snapshot's `endOffset`. There is no byte resume: a re-open is shown the current screen.
  `GrpcSessionTerminal.client` is `TerminalClient | null`: a **null client** (a transient transport
  blip) **pauses** the terminal — it stays mounted (its scrollback and the terminal engine instance survive),
  input is queued — and re-opens with a snapshot when a non-null client returns. Only a stream-end with a **valid**
  client (a real `pty_done`) evicts the runtime.

### Out of scope

- Persisting scroll position across session reconnects.
- A unified single-terminal surface (concatenating older + live into one scrollback) — would
  require either a prepend API or resetting the live terminal. The overlay double-buffer is the
  chosen permanent solution under the emulator's no-prepend constraint; a daemon-side PageList
  emulator is a future option if a prepend API never lands.
- Paged forward-fill: today the page terminal is filled with the entire retained capture
  (`0 → anchor`), which transfers all bytes even though the terminal retains only the last
  `scrollback` lines. A future optimization can page the forward-fill to fill the scrollback
  budget only (skipping bytes that would be discarded).

## User stories

### Story 1 — Reconnect and see the latest, then scroll up to earlier output

**Given** a session that has produced a large amount of output before I opened it,
**when** I open the terminal,
**then** I see the current last screen immediately (no wait for a full replay),
**and** a subtle "Load earlier output" affordance is visible at the top edge,
**and when** I activate it (scrolling with the wheel does not),
**then** a loading indicator appears while the older-history page terminal is forward-filled in
the background,
**and when** the fill completes, the page terminal swaps to the foreground (landed at its bottom,
seamless above where the live tip was) and I can scroll natively through the retained capture,
**and** live output keeps flowing into the live terminal underneath the whole time.

### Story 2 — Reach the bottom of retained history

**Given** I have started loading earlier output,
**when** a forward chunk arrives carrying `atEnd = true` (reached the anchor),
**then** the loading indicator disappears and the page terminal is foreground,
**and** further scroll-up gestures just scroll within the page terminal's scrollback (there is no
older history to fetch).

### Story 3 — Live output is not lost during the fill

**Given** the page terminal is mid-fill (a forward fetch is in flight),
**when** new live output arrives on the stream,
**then** it is written to the live terminal immediately (no buffering, no reset),
**and** the page terminal keeps appending older chunks as they resolve — the two streams are
independent.

### Story 4 — Return to live, then re-view history instantly

**Given** I am viewing the older-history page terminal,
**when** I activate "Back to live" (or scroll down at the bottom of the page terminal),
**then** the live terminal swaps back to the foreground (it has stayed current underneath),
**and** a "View history" affordance appears; activating it (or scrolling up again) swaps back to
the page terminal instantly, with no new fetch.

### Story 5 — A transport blip does not evict the terminal, and a reconnect shows the current screen

**Given** I am viewing a live terminal running a full-screen TUI,
**when** the transport blips (the daemon client goes `null`) and then returns,
**then** the terminal stays mounted throughout (its scrollback and the terminal engine instance survive;
input is queued and flushed once the stream re-opens),
**and** the reconnect opens the stream with `mode = SNAPSHOT`,
**and** the host sends one snapshot of the screen as it is now, then only output written after it,
with contiguous offsets — so the terminal shows the current screen immediately, without a resize and
without waiting for the TUI to repaint,
**and** only a real stream-end with a valid client (a `pty_done`) evicts the runtime.

## Wire contract (recap)

Consumed from the unification changeset (forward-chunk shape):

- The snapshot frame that opens a host terminal stream carries `end_offset` (the anchor) and
  `at_oldest`; every later frame carries its `start_offset` / `end_offset`. (On a legacy `TAIL`
  open, the initial replay frame carries the anchor and live tail frames carry `0`.)
- `GetTerminalHistory(session_token, session_id, terminal_id, from_offset, until_offset,
  max_bytes)` — server-streaming; yields one
  `TerminalHistoryChunk{data, start_offset, end_offset, at_oldest, at_end}` starting at
  `from_offset`, then closes. The client appends it to the older terminal, advances
  `from_offset` to the chunk's `end_offset`, and calls again until `at_end = true` (reached
  `until_offset` / the capture tip).
- For a session's `main` terminal whose process has exited, the daemon answers the same call from the
  session's recording of it, with the offsets the live terminal had
  ([terminal sessions § History of a stopped agent terminal](../daemon/terminal-sessions.md#history-of-a-stopped-agent-terminal)).

## Component contract

### `TerminalView`

- New `scrollback` prop (default `0`). The live terminal passes the default `0` — always pinned
  to the live tip, no native scrollback, so neither primary-screen nor alternate-screen (DEC 1049)
  repaints accumulate as duplicate panes. The older-history page terminal passes a large value
  (e.g. `50000`) so the full retained capture fits.
- New `testId` prop (default `"terminal"`); the page terminal passes
  `"terminal-older"` so tests can target each instance.
- Imperative handle gains `scrollToTop()`, `scrollToBottom()`, `isPinnedToBottom()` (viewport
  at the bottom), `scrollToLine(line)`, `scrollLines(amount)`, `getScrollbackLength()`, and a
  native `getScrollbar()` returning `{ total, offset, len }` — the single source of truth for
  viewport position, in the same coordinate space as `scrollToLine` (`total = scrollbackLength +
  rows`, `offset` = the top-based `getViewportTop()` clamped to `[0, scrollbackLength]`, `len = rows`). The gRPC wrapper
  uses these to detect the scroll-up-on-live / scroll-down-on-page gestures, land the page
  terminal at its bottom after a swap, and expose the viewport position to tests/scrollbar UI.
- **Mouse-tracking gating:** xterm.js's own wheel handling reads the TUI's mouse-tracking mode;
  when tracking is on, the wheel is reported to the TUI (SGR button 64/65) and never triggers the
  forward-fill. (On the live terminal, typing returns the viewport to the bottom through xterm's
  scroll-on-keystroke; output arriving while the viewport is scrolled up does not move it.)

### `TerminalSession`

- New prop: `historyFetcher?: (fromOffset: bigint, untilOffset: bigint) =>
  Promise<HistoryChunk | null>` — built by `GrpcSessionTerminal` from
  `createForwardHistoryFetcher(client, …)`. When absent, no lazy history (the component behaves
  as today, minus the indirection, and no page terminal is rendered).
- The `GrpcStream.onMessage` payload type is widened from `Uint8Array` to the full
  `SessionTerminalOutput`-shaped frame `{ data: Uint8Array; endOffset: bigint; atOldest: boolean }`
  so the anchor reaches the shared component. (No backwards compatibility —
  `GrpcSessionTerminal` is the only producer and is updated in lockstep.)
- On the first frame with `endOffset > 0`, the component captures the anchor (in state, so the
  affordance re-renders immediately). The anchor's `atOldest` gates the affordance; its `endOffset`
  is NOT used as the fill upper bound (it is stale after a reconnect/eviction). The
  `TerminalHistoryForwardLoader` is constructed lazily on the first fill, bounded by the current
  cumulative output offset (the live tip) at that moment.
- Renders a second, **hidden** older-history page terminal (`scrollback > 0`, `testId =
  "terminal-older"`, `preventFocusOnTap`) **overlaid behind** the live one in the same
  rect. Both panes render the **model's engines** (`src/model/terminalModelStore.ts`), which parse
  every frame with or without a view mounted; the panes themselves render only while the terminal
  holds a view slot (`view` state (`"live" | "page"`) controls `visibility`/`z-index`/`pointer-events`;
  each pane exposes `data-foreground` for test assertions).
- **Live terminal scrollback `LIVE_SCROLLBACK`** (10,000 normal-screen lines). The live terminal is
  pinned to the live tip until the operator scrolls up into its scrollback; the alternate screen
  never accumulates scrollback, so the pane-duplicating TUIs (Claude, tmux, vim) cannot leave
  duplicate panes, and inline normal-screen TUIs may — accepted. While the viewport is scrolled up,
  `useLiveViewportFollow` reports it and `JumpToLivePill` offers the way back to the bottom.
- **No wheel-driven pane switch:** the live pane's capture-phase wheel listener only routes the
  wheel to a mouse-tracking TUI; it never starts the fill or swaps panes. The page pane has no
  wheel listener.
- Forward-fill algorithm (triggered only by the "Load earlier output" affordance):
  1. If `filling` or `filled`, no-op.
  2. Set `loading` (show the loading indicator over the foreground pane).
  3. While `!loader.done`: `await loader.loadNext(fetcher)`; if the chunk is non-null and
     non-empty, write it to the page terminal.
  4. Clear `loading`; set `filled`; set `view = "page"`; on the next frame, `scrollToBottom()` the
     page terminal so the user lands on the newest pre-anchor line (seamless).
  5. Live bytes continue flowing to the live terminal throughout — no buffering, no reset.
- "Load earlier output" renders while `historyFetcher` is provided, the anchor is captured and not
  `atOldest`, `!filled && !loading`, and the live TUI does not own navigation. "View history"
  renders on the live pane once `filled`, under the same navigation condition. "Back to live"
  renders on the page pane.
- **TUI owns navigation:** after every live chunk that switches a DEC private mode or hard-resets
  the terminal (`ESC c`) — including chunks buffered until the terminal is ready —
  `TerminalSession` re-reads `isAlternateScreen() || hasMouseTracking()` from the live
  terminal, once the terminal has parsed the chunk (`onWriteParsed`). The engine reports no mode
  changes, so the chunk is the only signal.
- The page pane carries `data-color-scheme="history"` and a `grayscale` filter; the page terminal
  is constructed with a grey theme.
- **Page terminal Scrollbar mirror:** the page terminal's `getScrollbar()` is mirrored to a hidden
  `data-testid="terminal-page-scrollbar"` element (`{total,offset,len}`) so component tests can
  assert the native viewport position as the single source of truth.

### `GrpcSessionTerminal`

- Builds `historyFetcher = createForwardHistoryFetcher(client, { sessionToken, sessionId,
  terminalId })` (memoized) and offers it as the feed's `history`.
- Opens bidi `StreamSessionTerminalIO` with `mode = SNAPSHOT` on every open and forwards the full
  `SessionTerminalOutput` frame (data, offsets, `snapshot`) through the `GrpcStream`. Keystrokes go
  up the same stream with cumulative input offsets; refusal frames feed `InputRefusalTracker`
  ("Input not delivered").
- Removes the `onRegisterLoadOlderHistory` prop and the `historyLoaderRef` ownership (now lives
  in `TerminalSession`). ACK handling (`ackedInputOffset`) stays in `GrpcSessionTerminal`, which
  is why that call site still builds its own stream rather than opening one on the connection: a
  `TerminalFrame` has nowhere to carry a daemon's input acknowledgement.

## Acceptance criteria

1. **Affordance appears when older history exists.** Mount `TerminalSession` with a feed whose
   `history` is set and whose first frame carries `endOffset > 0` and `atOldest = false`:
   the `load-earlier-history` affordance becomes visible and the live pane is foreground.
2. **Affordance absent when no older history.** First frame with `atOldest = true` (or
   `endOffset = 0`): no `load-earlier-history` affordance.
3. **Activating the affordance shows the loading indicator and issues a forward
   `GetTerminalHistory` from offset 0 bounded by the current live tip.** The loading indicator is
   visible and the first `historyFetcher` call receives `fromOffset === 0n` and
   `untilOffset === <current cumulative output offset at fill time>` (≥ the initial `endOffset`,
   never the stale anchor after a reconnect/eviction).
4. **Older bytes are appended to the background page terminal.** After the first chunk resolves,
   the page terminal buffer contains the chunk's text; a second fetch is issued forward from the
   chunk's `endOffset`.
5. **`atEnd` swaps the page terminal to the foreground.** When a chunk carries `atEnd = true`, no
   further fetch is issued, the loading indicator is gone, the page terminal holds both chunks in
   order, the page pane is foreground (live pane hidden underneath), and "Back to live" is
   visible.
6. **Live bytes keep flowing during the fill.** Output pushed on the stream while a forward
   fetch is in flight is present in the **live** terminal buffer (and the page terminal
   independently holds the older chunk) — no reset, no loss.
7. **The wheel never switches panes.** A wheel-up on the live pane starts no fill and keeps the
   live pane foreground (before and after the first fill); a wheel-down at the bottom of the page
   pane keeps the page pane foreground.
8. **Back to live + re-view history is instant.** "Back to live" swaps to the live pane (which
   has stayed current); "View history" swaps back to the page pane with no new fetch.
9. **`GrpcSessionTerminal` no longer exposes `onRegisterLoadOlderHistory`.** The prop is gone;
   the runtime does not participate in history loading.
10. **No blank page on a stale/empty/failed fill.** After a reconnect that evicts the original
    anchor (or any fill whose fetch returns no bytes or errors), the page terminal does NOT swap
    to a blank foreground; the live pane stays foreground, the loading indicator clears, and the
    affordance remains available for a later retry.
11. **Every open asks for a snapshot.** First connect and every reconnect open
    `StreamSessionTerminalIO` with `mode = SNAPSHOT`; the snapshot renders the host's current screen
    in the live terminal with the grid unchanged and no grid change sent, and a contiguous delta then
    updates it.
12. **A transient transport blip does not evict the runtime.** While the daemon client is `null`
    (transport blip), the terminal stays mounted, input is queued, and a stream-end does NOT evict.
    When a non-null client returns, the stream re-opens with `SNAPSHOT`. Only a stream-end with a
    valid client (a real `pty_done`) evicts the runtime.
13. **History renders in a greyish color scheme.** While the page pane is foreground it carries
    `data-color-scheme="history"` and a `grayscale` filter; the live pane has no filter.
14. **No history offer while a full-screen TUI owns navigation.** While the live terminal is on the
    alternate screen or tracks the mouse, neither "Load earlier output" nor "View history" renders;
    leaving both restores the offer. A user already viewing history keeps "Back to live".

## Decisions & trade-offs

- **Bounded native scrollback (`LIVE_SCROLLBACK`, 10,000 lines) over `scrollback: 0`** (2026-12-12,
  reversing the earlier mitigation) — the live terminal keeps 10,000 normal-screen scrollback lines,
  so the wheel scrolls live output natively while it streams; a scrolled-up viewport stays put and a
  "Jump to live ↓" pill returns it to the bottom. The duplicate-pane mitigation is no longer needed:
  xterm.js never pushes alternate-screen content into scrollback, and the TUIs whose repaints caused
  the bug (Claude, tmux, vim) run on the alternate screen — so their panes can never accumulate.
  Inline normal-screen TUIs may leave duplicate frames in the scrollback; that is accepted. The
  older-history page terminal (forward-filled from offset `0` toward the anchor) still covers all
  pre-connect history, one toggle away.
- **Two overlaid, interchangeable terminals over a split pane or a single rebuilt terminal** —
  chosen because the emulator has no prepend API and resetting the *live* terminal would reintroduce
  the duplicate-pane bug. The two terminals share one rect and switch foreground/background, so the
  user sees a single seamless surface (no split-pane seam). The overlay is split across two
  instances (live = active screen at `LIVE_SCROLLBACK`, page = older PageList history view at
  `scrollback > 0`) — a single-terminal surface is infeasible under the emulator's no-prepend
  constraint. Cost: a brief loading indicator while the background page terminal is populated
  before the swap. Benefit: the live terminal stays duplicate-free, older bytes are appended
  forward (no reset flash), the two streams are fully independent, and swapping back to live is
  instant and current.
- **Progressive forward fill over one-shot reset+replay** — append-only, no resets. The user
  sees older output stream in as chunks resolve, and live output never pauses. The fill
  terminates naturally at the anchor (`atEnd`).
- **Native `Scrollbar { total, offset, len }` as the single source of truth** — the page
  terminal's viewport position is exposed in the same coordinate space as `scrollToLine`, matching
  ghostty's `PageList.Scrollbar`. This gives full viewport control (absolute row positioning) and
  a single source of truth for tests and any future scrollbar UI.
- **Mouse-tracking gating** — when the TUI has mouse tracking on, the wheel goes to the TUI,
  not the viewport, matching ghostty's `isMouseReporting` gate. (On the live terminal, typing
  returns the viewport to the bottom through xterm's scroll-on-keystroke; output arriving while the
  viewport is scrolled up does not move it.)
- **A history-fetcher callback over `Client` injection** — keeps `TerminalSession` decoupled
  from `TerminalSessionService` and unit-testable with a plain function double.
- **The emulator owns wheel routing** — xterm.js reports the wheel to a mouse-tracking TUI, sends
  arrow keys on the alternate screen and scrolls the normal screen itself. No component listener
  routes the wheel, so each wheel step reaches the TUI once.
- **Manual history toggle over wheel-driven switching** (2026-10-09) — scrolling inside a TUI
  kept dropping the user out of the live view; an explicit toggle plus a greyed-out history pane
  makes which view you are in unmistakable.
- **Live terminal always streaming; rendered while among the four most recently shown** — the live
  terminal's model is never unmounted or reset, so returning to the live tip is always instant and
  current, even after browsing history for a while. Its *view* — DOM and GPU renderer — exists only
  while the terminal holds one of the four view slots
  ([the session terminal](../../../packages/tddy-terminal-web/docs/terminal-session.md#the-terminal-model-store-and-the-view-cap)):
  a terminal that gave its slot up keeps streaming into its model, and showing it again re-attaches
  the same engines with the scroll position it was left at.

## Future scope

- Carry offset metadata and a snapshot on a room-carried session's terminal frames, so its fill can be
  anchored and its reconnect shown the current screen the way the host path is (`#term-snapshot` 4/4,
  [#763](https://github.com/uppin/tddy-coder/pull/763)). Scrollback itself already works there, unanchored.
- A unified single-terminal surface if a future emulator release adds a prepend/insert-at-top
  API that does not require a live-terminal reset, or a daemon-side PageList emulator that holds
  the terminal state and renders the visible window over RPC.
- Paged forward-fill: today the page terminal is filled with the entire retained capture
  (`0 → anchor`), which transfers all bytes even though the terminal retains only the last
  `scrollback` lines. A future optimization can page the forward-fill to fill the scrollback
  budget only (skipping bytes that would be discarded) — and with it, refill only the history a
  restored viewport actually needs after a re-open.
