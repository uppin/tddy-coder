# 2026-12-12 — Terminals keep their state in memory; only the four most recent are rendered

**Type:** Architecture Change

PR [#1219](https://github.com/uppin/tddy-coder/pull/1219) (`#term-buffer` 3/3, stack `live-scrollback`
position 2 of 2, based on #1216).

## What changed

Every attached session's terminals keep streaming, but at most **four** of them — across every
attached session and tab — hold a rendered view. A terminal's state (parsed screen, scrollback,
modes, scroll position, history page) moved into a **terminal model store** outside the component
tree, and rendering became a granted **view slot**:

- **`TerminalModelStore`** (`tddy-terminal-web/src/model/terminalModelStore.ts`) holds one
  `TerminalModel` per `terminalModelKey(sessionId, terminalId)`. The model owns the feed
  subscription (output-offset accounting, lazy-history anchor capture), the live and page engines
  (created eagerly, parsing with or without a view), the history page's filled state, the
  remembered viewport, and the feed's end. A second acquire with the same feed reuses the model; a
  re-opened stream (a transport blip's new feed under the same key) **rewires** the model onto it,
  keeping its buffers. `release` closes the stream and disposes the engines.
- **`TerminalViewSlots`** (`terminalViewSlots.ts`): LRU, `TERMINAL_VIEW_CAP = 4`; the shown
  terminal always holds a slot; `forget` frees a released terminal's slot for nobody.
- **The engine detaches.** `TerminalEngine` gained `attach`/`detach`/`attached`; the xterm.js
  `Terminal` is created with the engine and parses writes whether or not it is on a page.
  `detach` releases the WebGL renderer and removes the element while the terminal keeps its state;
  `attach` re-parents the same element into any container and reloads WebGL. `TerminalView` takes
  an `engine` prop to show a caller-owned engine (attaching it, never disposing it).
- **`TerminalSession` is a view**: it takes `modelKey` and `shown`, renders its panes only while it
  holds a slot, lands the viewport where the last view left it, and holds a private model (with its
  stream's lifetime) when mounted bare. The live/page pane pair with their affordances was
  extracted into `TerminalSessionPanes.tsx` behaviour-unchanged.
- **Owners in `tddy-session-web`**: `GrpcSessionTerminal` and the room-carried Agent pane
  (`OwnedTerminalSession.tsx`) acquire their terminal's model with the feed they opened and release
  it when they unmount; `SessionRuntime` reports which terminal is on screen. Stream lifetime
  (tab close, session detach, stream end) is unchanged.
- **Storybook**: `TerminalViewCap.stories.tsx` — five simulated terminals behind tabs; showing the
  fifth evicts the first; going back restores it with its scrollback and scroll position. The story
  mounts `TerminalSession` inside `UploadProgressProvider`, as the scroll-mode stories already did.

## Decisions (from the operator, 2026-12-11)

- **LRU, cap 4, keep streaming**; **detachable xterm.js terminal over `@xterm/headless` +
  serialize** (no new dependency; instant restore, no re-serialize; costs an xterm `Terminal` per
  attached terminal in memory). Owners keep stream lifetime; only rendering follows the slots.
- Store and slots come from React context with module defaults, so tests and stories inject their own.

## Acceptance tests (all green on the wrapped state)

- `tddy-terminal-web`: `terminalViewSlots.test.ts` (7, bun); the engine contract's detach/attach
  half (`TerminalEngineContract.cy.tsx` 24/24); `TerminalViewCap.cy.tsx` (5, on n1's simulator);
  `TerminalSession.cy.tsx` 9/9 and `TerminalLiveScrollback.cy.tsx` 9/9 unchanged in behaviour.
- `tddy-session-web`: `SessionTerminalViewCap.cy.tsx` (4 — the cap across a session's tabs, restore
  without a new stream, closing an evicted tab still closes its stream, evicted terminals keep
  streaming) over the in-memory `TerminalSessionService` backend, which now records
  `closedTerminalStreams`; the tab-strip, feed-recovery, input-ack and background-terminal suites
  pass unchanged.
- `tddy-web`: the scoped Storybook e2e `terminal-view-cap-stories.cy.ts` (1).

## Housekeeping recorded here

- **`docs/dev/todo/2026-12-12-terminalsession-ts-reached-500-lines.md` was resolved and deleted**
  (added by #1216 when `TerminalSession.tsx` reached the 500-production-line budget). As the stack's
  top node, nothing above `#1219` touches the file any more; the pane pair — the todo's named seam —
  was extracted, taking the file from 529 to 405 production lines with behaviour unchanged
  (terminal-web component specs re-run green on the extraction).
- **`TerminalInputAckAcceptance`'s transient `TypeError: … 'timeRemaining'` root-caused and fixed**:
  a bare `cy.clock()` fakes `requestIdleCallback` too, and a faked one fires its callback without
  the deadline xterm reads. The four overlay tests now clock only `setTimeout`/`clearTimeout`
  (the same fix the four `PrStack*` specs already carried); three consecutive 5/5 single-spec runs.
- **500-production-line gate over the PR range**: no file at or over budget —
  `TerminalSession.tsx` 500 → 405 (decomposed), `GrpcSessionTerminal.tsx` 442 → 451,
  `SessionRuntime.tsx` 426 → 436 (both under budget, no record warranted).
- **Code issues**: `packages/tddy-session-web/docs/code-issues/oversized-file-session-main-pane.md`
  stays open, unclaimed and untouched (its file was not modified; the shown-terminal reporting this
  node added lives in `SessionRuntime`, the record's preferred mitigation). The two
  `2026-11-07` typecheck entries stay open — this PR added no new `tsc` error in either package
  (error sets identical before and after). No new code issue was filed.
- **Backlog delta of the stack (`#1216` + `#1219`) against master**: one entry edited
  (`2026-07-28-terminal-native-scrolling-model.md`, by #1216, recording the live scrollback's
  landing) and none added; the deleted entry above was added and resolved within the stack. The
  edited entry's remainders (persisted scroll position across reconnects, the PageList unification)
  need wire/daemon work beyond this stack's surface — left with their reasons.
