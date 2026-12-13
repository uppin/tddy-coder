# The session terminal (`src/TerminalSession.tsx`, `rpc/connections/terminal.ts`)

One terminal component renders every session, on every wire. It takes a **terminal feed** — a byte
stream, and a history fetcher where one can be served — and knows nothing else. It imports no
`livekit-client`, constructs no `Room`, and mints no token.

What decides whether a terminal can scroll back is the feed, not the transport. A session carried
over its own LiveKit room and a session served by its host daemon render the same component, offer
the same scrollback, and differ only in which feed was opened for them.

Feature docs: [Web terminal](../../../docs/ft/web/web-terminal.md) ·
[Terminal replay and lazy scroll](../../../docs/ft/web/terminal-replay-lazy-scroll.md) ·
[Session terminal tabs](../../../docs/ft/web/session-terminal-tabs.md).

## The feed

```ts
interface TerminalFrame {
  readonly data: Uint8Array;
  readonly endOffset: bigint;   // zero on a live tail frame of an unstamped wire
  readonly atOldest: boolean;
  readonly snapshot?: boolean;  // a screen snapshot: one repaint, written as-is (it begins with RIS)
  readonly startOffset?: bigint; // set on every frame of a stream opened with a snapshot
}

interface TerminalStream {
  send(data: Uint8Array): void;
  onMessage(fn: (frame: TerminalFrame) => void): void;
  close(): void;
}

interface TerminalFeed {
  readonly stream: TerminalStream;
  readonly history?: TerminalHistoryFetcher;
  readonly ended?: Promise<void>;
}
```

`history` is optional because not every wire can replay. `ended` settles when the far end of the
stream is gone: the feed owns the read loop, so the end of a session is a fact only it holds, and the
component reads it rather than inferring one from silence.

**`feedSupportsHistory(feed)` is the one place that question is asked.** It reads the *value*, never
`"history" in feed` — a provider that builds its feed conditionally produces the key either way, and
a membership test would offer a scrollback control that calls `undefined`.

## `SessionConnection.openTerminal(options)`

A [session connection](../../tddy-web/docs/session-connections.md) opens its own terminal. The connection already knows
the host, the session and the wire; `TerminalOptions` carries the four things it provably cannot:

| Option | Why the connection cannot know it |
|---|---|
| `terminalId` | a session has several terminals; `""` is the reserved main one |
| `sessionToken` | `createAuthGateInterceptor` fills this field on **unary** calls only, and the terminal RPCs stream (bidi `StreamSessionTerminalIO`, server-streaming `GetTerminalHistory`), so the operator's access token has to be threaded in |
| `controlToken` | a **getter**, read at send time — see below |
| `initialGrid` | the PTY resize before the snapshot, so the screen is serialized at the width the pane draws at; replaying at the wrong width is what garbled a 220-column buffer |

**`controlToken` is a getter, and that is load-bearing.** The control lease moves between screens: a
value snapshotted when the feed was built goes stale the moment another screen claims the terminal,
after which the daemon refuses every keystroke — and terminal input has no reply the component
renders. Reading it per send is what keeps a handover from turning into a terminal that looks alive
and accepts nothing.

## The two feeds

### `openRoomTerminalFeed` — `connections/livekit/roomTerminalFeed.ts`

Bytes travel `terminal.TerminalService/StreamTerminalIO`, addressed at the participant the session's
own process serves on — the only method that participant answers. Input is queued and drained into
one message per tick rather than one message per keystroke, so rapid typing and pastes cannot
overflow the data channel's send buffer. The stream is not opened until that participant is on the
roster, and a feed closed while still waiting deregisters its listener rather than leaving one on a
room nobody is watching.

**History does not travel that way, and this is the point of the design.** A session room serves the
PTY and nothing else, so scrollback has to be asked of the **host daemon**, which is where the
capture ring lives. The feed therefore takes its bytes from the session participant and its history
from the host — reaching past the room for that, and only that, without moving a single output byte
off it.

`controlToken` is not read here: `StreamTerminalIO` writes straight to the PTY handle the session's
own process holds, so there is no lease to compare against — room membership *is* the authorisation.

**Every open asks for a snapshot.** The stream's first message — the empty one that starts the
bridge's read side — carries `requestSnapshot: true`, and the server answers with a snapshot frame
(`snapshot: true`, beginning with RIS) and then offset-stamped deltas, the same contract as the host
path. Each frame goes through a `TerminalFrameContinuity`: a frame that does not continue the screen
is dropped, and the first one of a run makes the request half yield one `requestSnapshot` message on
the same stream; the next snapshot re-arms it. `TerminalFrame.{snapshot,startOffset,endOffset}` are
filled from the room's frames, so a fill this feed drives is anchored like the host's.

### `openDaemonTerminalFeed` — `connections/terminalFeed.ts`

The session's host, which both carries the stream and holds the capture. One bidi
`terminal_session.TerminalSessionService/StreamSessionTerminalIO` call carries the output down and the
keystrokes up, over RPC over LiveKit or RPC over Tauri IPC — the two providers every host connection
comes from, both able to carry a streaming request body.

**Every open asks for `SNAPSHOT`** — first connect, reconnect after a blip, remount. The opening
message names the terminal, presents the control token and the measured grid, and sets
`mode = SNAPSHOT`. The host answers with the screen as it is now: one snapshot frame
(`snapshot: true`), which begins with RIS so the live terminal writes it as-is, then only the bytes
written after it, every frame stamped with `startOffset` / `endOffset`. A re-open is therefore a fresh
VT shown the current screen at once — no resize, no SIGWINCH, no wait for the application to repaint,
and no byte resume to track. `TerminalStreamOffset` takes the absolute `endOffset` of every frame.

Each `send` becomes one stdin message on the request half, carrying a cumulative `input_offset`
counted by the feed and the control token read at that instant.

Every frame is stamped with the terminal it came from; one belonging to another terminal is dropped
rather than painted, and the stream stays open — a mis-routed frame says nothing about the frames
after it. An acknowledgement frame carries neither bytes nor an anchor and is skipped.

#### Continuity guard and resync (`lib/terminalFrameContinuity.ts`)

Every frame with bytes or an anchor goes through a `TerminalFrameContinuity` before it is painted.
`accept(frame)` returns `"paint"` for a snapshot (which sets where the next delta must start) and for
a delta whose `startOffset` is the previous frame's `endOffset`; anything else — a hole, an overlap, a
delta with no offset or before any snapshot — is a `"gap"`, and every delta after a gap is a gap too
until the next snapshot, because none was computed against the screen on display. `route(frame)`
layers the request on top: `"paint"`, `"drop-and-ask"` for the first gap of a run, `"drop"` for the
rest. On `"drop-and-ask"` the feed's request half yields one message with no data and
`requestSnapshot: true` on the **same** open stream — no re-open — with the current control token; it
is a read, so a watcher without the lease may send it. The host answers with a snapshot frame at a
new sequence point (see the tddy-terminal-rpc
[resync contract](../../tddy-terminal-rpc/docs/terminal-session-service.md#resync-at-any-point)),
which repaints the screen and re-arms the ask. The host also resyncs on its own when this subscriber
lags its broadcast, and that snapshot passes the guard the same way.

`GrpcSessionTerminal` runs the same guard and the same request on its own bidi stream (see *Current
limits*); `#term-snapshot` 4/4 reuses it for the room feed.

### Input refusals (`InputRefusalTracker`, `connections/inputDelivery.ts`)

The control lease bars writing, not reading: a pane opens and shows the terminal whether or not its
screen holds the lease (a watcher, or a screen re-opening after another took control), and only what
it types — keystrokes, pastes and its resize OSC — is refused.

The bidi stream has no per-send answer, so the host reports a dropped chunk on the output half: a
refusal frame carries `refusedInputOffset` (the chunk's cumulative input offset) and `inputRefusal`
(the reason, "terminal controlled by another screen"). `InputRefusalTracker` turns those frames into
`onInputDelivery` reports: a refusal raises **"Input not delivered"** with the reason, and the
indicator stays until an ACK reaches **past** the refused offset — proof a later chunk was applied. An
ACK at or below it clears nothing. The stream is not closed by a refusal, so re-claiming control
resumes typing on it. Both host terminal paths — `openDaemonTerminalFeed` and `GrpcSessionTerminal` —
use the tracker. The room's `StreamTerminalIO` reports nothing and never calls `onInputDelivery`.

## Anchored and unanchored fills

Scrollback is a forward fill: `TerminalHistoryForwardLoader` starts at the oldest retained byte and
pages forward until it reaches the live tail, appending into a second, read-only page terminal held
behind the live one.

The loader's anchor is `bigint | null`, and the distinction matters more than it looks:

- **A number** is the `endOffset` the open's first anchored frame reported — on a host terminal, the
  snapshot's `endOffset`, its sequence point. An anchor of `0` means the
  terminal has captured nothing, so there is nothing to page and the fill is done before it starts.
- **`null`** means no frame of the open has reported an offset past zero, so there is no anchor to
  compare against: the fill runs to the capture tip and ends on the first chunk that reports `atEnd`.

Collapsing the two onto `0` would page a terminal that has produced no output.

Termination is `atEnd` only. `atOldest` is **not** a terminator: the first chunk of a forward fill
normally reports it while the fill continues, so ending on it would truncate every fill to one page.

## What the component still owns

The feed decides what can be done; the component does it. The live terminal keeps
`LIVE_SCROLLBACK` — 10,000 lines of normal-screen scrollback — so the wheel scrolls live output
natively while it keeps streaming in; the alternate screen never adds to it, because xterm.js never
pushes alternate-screen content into scrollback and the agent runs on the alternate screen. A
viewport scrolled up into that scrollback stays put while output arrives; `useLiveViewportFollow`
(`src/session/useLiveViewportFollow.ts`) reports it, re-reading the viewport position on every
scroll and after every parsed write, and `JumpToLivePill` (`src/session/JumpToLivePill.tsx`) offers
the "Jump to live ↓" way back to the bottom (`data-testid="jump-to-live"`) while it holds. Typing
returns the viewport to the bottom through xterm's own scroll-on-keystroke. The page terminal keeps
its 50,000-line scrollback for the forward-filled older history, and the panes swap on the explicit
affordance. The two overlaid panes and their affordances are rendered by
`TerminalSessionPanes` (`src/session/TerminalSessionPanes.tsx`) around the model's engines; the
component renders the status strip,
zoom bounds, mobile keyboard, shortcut drawer, file drop and upload that both of its predecessors
rendered identically.

Dropped paths go to the PTY through `pasteInput` — the terminal handle's `paste`, bracketed when the
program enabled DEC 2004 — rather than `sendInput`, so a program that tells pasted text from typed
text (Claude Code attaching a pasted image path) sees a drop as the paste a native terminal would
send. `readsLocalPaths` (from `SessionRuntime`, via `GrpcSessionTerminal` for gRPC terminals) is
handed to the drop zone, and decides whether a file dropped inside Tddy Desktop arrives as its real
path or is uploaded; see [terminal-file-upload.md](terminal-file-upload.md#tddy-desktop-drops-arrive-from-the-window-not-the-dom).

Panes state their stacking inline, bottom-up: terminal panes `2`, the terminal-control mutex overlay
`3`, an open agent conversation `4`. A CTA that claimed its layer only through utility classes would
be painted over by the terminal canvas, leaving a session another screen controls looking interactive
while swallowing every key.

## The terminal model store and the view cap

A terminal's state lives apart from the component that renders it
(`src/model/terminalModelStore.ts`, `src/model/terminalViewSlots.ts`):

- **`TerminalModelStore`** holds one **`TerminalModel`** per `terminalModelKey(sessionId,
  terminalId)` (`""` is the Agent's terminal). A model owns the terminal's **feed subscription** —
  the output-offset accounting and the lazy-history anchor capture, and the writing of every frame
  into its engines (tapped for OSC 52 there: every byte the terminal takes in crosses the model,
  so the clipboard copy does not depend on which view is mounted) — its **live and page engines** (created the moment the model is, so output is
  parsed with or without a view), the history page's filled state, and the **remembered viewports**
  the last view left the live terminal and the history page at. `acquire(key, feed)` creates it on first acquire and
  reuses it afterwards; a **re-opened stream** (a new feed under the same key, a transport blip's
  re-open) **rewires** the model onto the new feed — the buffers survive, as the snapshot repaints
  over them, and the re-open's snapshot repaint is what makes the model forget the live viewport
  it remembered (it no longer points at real lines; the page engine is untouched by a snapshot and
  keeps its memory). `release(key)` closes the feed's stream and disposes the engines.
- **The owner acquires and releases.** The component that opened the stream
  (`useOwnedTerminalModel(key, feed)`) acquires the terminal's model while it is mounted and
  releases it when it unmounts — that is what closes the stream, on a tab close, a session detach
  or a stream end, whether or not the terminal ever had a view. In `tddy-session-web` those owners
  are `GrpcSessionTerminal` and the room-carried Agent pane (`OwnedTerminalSession.tsx`); the
  store and the slots come from React context with module defaults, so a test or a story injects
  its own.
- **`TerminalViewSlots`** grants at most `TERMINAL_VIEW_CAP = 4` views across every attached
  session and tab, chosen least-recently-shown: `show(key)` marks a terminal most recent and
  returns the key it evicted (the shown terminal never evicts itself, even at capacity 1),
  `forget(key)` frees a released terminal's slot, and `subscribe` reports every change of hands.
- **`TerminalSession` is a view.** It takes `modelKey` and `shown`: while it holds a slot it
  renders its panes — `TerminalSessionPanes` attaching the model's engines — and on a ready live
  pane it lands the viewport where the last view left it (the live tip when that view was following
  it; the page pane lands where the last view left it the same way). Losing the slot unmounts the view's DOM (the engines detach, releasing their WebGL
  contexts) after remembering the viewport; regaining it re-attaches the same engines — **no new
  stream, no snapshot**. Without a `modelKey` the component holds a private model for its mount,
  acquired with its feed and released on unmount, so a bare mount's stream closes as it always
  did.

The component also persists the viewport the viewer left the terminal at, so a page reload or a
stream re-open restores it. `lib/terminalViewportPersistence.ts` stores, per
`sessionId/terminalId`, the foreground pane and the reading position as a distance in lines from
that pane's newest end (`0` = following the live tip) in `sessionStorage` — the `screenId.ts`
precedent: per-tab, survives a reload, dies with the tab. The view writes it on every viewport
move of the foreground pane and on every pane swap (the write that would repeat the last value is
skipped — the live pane's viewport advances with every output chunk while it follows the tip, and
the value it then holds never changes). A private model persists nothing: it outlives nothing.

The restore is the history double buffer's (`useHistoryDoubleBuffer`), decided on the (re)open a
view observes — the first replay frame of a model born with the view (a reload), or a kept model's
feed rewire. A viewer following the tip stays on live and nothing is fetched. A scrolled-up viewer
(one on live or on the history page) gets the forward fill run for them and lands in the history
page at the remembered distance from its newest end — after a snapshot repaint the live engine no
longer holds the pre-reconnect scrollback, and the page is the surface that holds those lines. A
kept model whose live viewport still remembers a user scroll was not repainted since: the panes'
ready landing restores it from the model, and the persisted value stays stored for the next
reload. A failed or empty fill never swaps to a blank page: the viewer stays on live and the
"Load earlier output" affordance remains for a later retry. While a restore is pending, the view
holds its persistence writes, so the opening stream's programmatic scrolls cannot overwrite the
remembered position a failed attempt leaves for the next reload.

The component's other per-frame view concerns ride on the model's frame stream (`model.onFrame`):
byte metering, the offset surfaced to the parent (`onOffsetUpdate`), the debug and test probes'
captures, and the live mode watching. The feed's end (`feed.ended`) is the model's knowledge too —
a terminal that ended while it had no view shows the ended state at once when a view returns.

Feature docs: [Session terminal tabs — the view cap](../../../docs/ft/web/session-terminal-tabs.md#the-view-cap).

## The tab strip (`tddy-session-web`'s `src/SessionTerminalTabs.tsx`)

A session's extra terminals are tabs beside the Agent tab. `useSessionTerminals` holds them as
`{ terminalId, kind }[]`, seeded from `ListTerminalSessions` on attach, and `open(kind)` calls
`StartTerminalSession` with that `kind` (`"bash"` or a CLI harness's session type) and focuses the
result; a refusal lands in `sessions-terminal-error` and opens no tab. Tab labels are built in tab
order as the kind's name plus a per-kind ordinal ("Bash 1", "Warp 1"), by `terminalKindLabel`.

The `+` is `NewTerminalMenu.tsx`: a button and a `role="menu"` list of bash followed by
`CLI_HARNESS_OPTIONS`. `SessionTerminalTabs` renders it as the last child of the `overflow-x-auto`
tab list, in a `sticky right-0 bg-background` wrapper, so it follows the last tab and stays at the
scroller's edge when the tabs overflow; the full-screen control stays outside the scroller. The menu
is portaled into `document.body` (a scroll container clips absolutely-positioned descendants) and
placed under the button from its bounding rect, re-placed on resize and on any scroll while open, and
clamped to the viewport with an 8px margin. Its `position`, `top`, `left` and `z-index` are inline
styles: the coordinates are computed at run time, and the component harness loads no CSS, so classes
alone painted the portaled menu under the page. The outside-press listener counts a press inside the
portaled panel as inside. Its Escape and outside-press listeners are attached only while the menu is
open. A `sessionType` (passed from `SessionRuntime`) whose served launch kind is `tddy_coder`
(`knownSessionLaunch`) limits it to bash and lists no tmux sessions; any other, or an unset one,
offers every served harness. `cliHarnessOptions.ts` is the one list both the menu and the Create
pane's `CreateSessionTypeToggle` read: the options are the session types the daemon declares, each
with its label and launch kind (`sessionTypeOptions` over `ListAgentsResponse.session_types`),
registered by every listing (`registerSessionTypeOptions`, read back as `knownSessionTypes` and
`knownSessionLaunch`), beside `BASH_KIND`, `NO_AGENT_SESSION_TYPE` (`workspace`, mirroring
`tddy_workflow::NO_AGENT_SESSION_TYPE`) and `terminalKindLabel`. The bundle hard-codes no agent and no
session type besides `workspace`.

In Cypress, `terminalSessionServiceBackend.ts` records `startedTerminalKinds` and lists each started
terminal with its requested kind; `sessionTerminalTabsPage.ts` offers `newTabMenu()` and
`newTabOption(kind)`. Feature doc: [Session terminal tabs](../../../docs/ft/web/session-terminal-tabs.md).

## The live terminal simulator (`scripts/live-terminal-sim/`)

`LiveTerminalSimulator` (`scripts/live-terminal-sim/liveTerminalSimulator.ts`, exported as
`tddy-terminal-web/live-terminal-sim`) is a dev/test tool beside `scripts/wheel-tui/`: an in-memory
`TerminalFeed` whose program advances one step per `tick()` — numbered normal-screen lines in
`scroll` mode, an alternate-screen frame that repaints per tick and counts the SGR wheel reports it
receives in `fullscreen` mode. `start(intervalMs)` / `stop()` drive it on a timer for Storybook
stories; tests drive `tick()` themselves. Like the PTY bridge, it consumes the terminal's grid
report before the program sees input. The scroll-mode and full-screen-mode stories
(`components/Terminal Scroll Modes` in `tddy-storybook`) run on it, and the component and e2e specs
mount it through `cypress/support/drivers/liveTerminalDriver.tsx`.

## Current limits

- **Two host terminal paths build the same stream.** `SessionRuntime` opens a terminal through the
  connection only for a connection that carries media, which a host-served session never does, so
  `GrpcSessionTerminal` (the host-served Agent and bash panes) builds its own bidi
  `StreamSessionTerminalIO` call with `SNAPSHOT` beside `openDaemonTerminalFeed`. It does so because it
  accounts un-acknowledged input, and a `TerminalFrame` has nowhere to carry a daemon's input
  acknowledgement; routing that path through the feed would silently drop the enqueued-input overlay.
  The two keep identical request queues (open message, then one message per send). Leftover
  resume-by-offset plumbing — `TerminalResumePoint`, `TerminalSession.onOffsetUpdate` — is
  written but no longer read in production (backlog:
  `2026-10-25-web-host-terminal-feed-leftovers-after-snapshot`).
- **The continuity guard is wired twice.** Because of the two paths above, the gap handling
  (`TerminalFrameContinuity.route`, the `requestSnapshot` message on the request queue) is repeated
  in `openDaemonTerminalFeed` and `GrpcSessionTerminal`; it goes when the paths are merged.
- **A jailed terminal refuses the snapshot open** (`FAILED_PRECONDITION`) only until its runner has
  reported the PTY's size to the host, which it does as soon as the PTY opens.
