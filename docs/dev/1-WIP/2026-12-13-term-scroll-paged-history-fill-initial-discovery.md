# Initial Discovery: Terminal native scrolling — restore + paged fill (whole work)

**Changeset**: 2026-12-13-term-scroll-paged-history-fill.md
**Date**: 2026-12-13
**Passes**: 1

## Combined Conclusions

- Backlog source: `docs/dev/todo/2026-07-28-terminal-native-scrolling-model.md` (three items:
  persisted scroll position, daemon-side PageList single terminal, paged forward-fill). Operator
  decision 2026-12-13: plan items 1+3 now; PageList deferred (live terminal already scrolls
  natively since #1216, so PageList's remaining value is only removing the grey history overlay —
  not worth a daemon emulator design now). Restore must survive reload + reconnect. Shape: two
  standalone PRs, no `gh stack` (no dependency between nodes).
- State A (live): `LIVE_SCROLLBACK = 10_000` normal-screen lines in
  `packages/tddy-terminal-web/src/model/terminalModelStore.ts:36` (#1216, merged 2026-12-12);
  alternate screen never accumulates scrollback. `JumpToLivePill` + `useLiveViewportFollow`
  (`src/session/useLiveViewportFollow.ts`) report a scrolled-up viewport.
- State A (model/view): `TerminalModelStore` holds one `TerminalModel` per
  `sessionId/terminalId` with live+page engines, parses frames with or without a view; view cap
  `TERMINAL_VIEW_CAP = 4` (#1219). The model already remembers the live viewport across view-slot
  loss (`RememberedViewport = number | "bottom"`, `rememberViewport`, restored on next view) —
  but NOT across a stream re-open or a page reload: every open is `SNAPSHOT`
  (`terminal-session-service.md` § Snapshot opens), the snapshot begins with RIS and repaints the
  live engine, landing at the live tip; a reload destroys the store. Page viewport is never
  remembered (a fill/swap lands `model.page.scrollToBottom()` in
  `src/session/useHistoryDoubleBuffer.ts:139`).
- State A (fill): `useHistoryDoubleBuffer.startForwardFill` fills the page engine forward from
  offset `0` to the current live tip (`model.offset`) via `TerminalHistoryForwardLoader`
  (`packages/tddy-client-web/src/lib/terminalHistoryLoader.ts`), one `GetTerminalHistory` chunk at
  a time, unbounded by the page budget. `PAGE_SCROLLBACK = 50_000` lines
  (`terminalModelStore.ts:39`); bytes beyond what 50k lines retain are transferred then discarded
  by xterm.js. Wire: `GetTerminalHistory(from_offset, until_offset, max_bytes)` in
  `packages/tddy-terminal-rpc/proto/terminal_session.proto:169`; daemon capture ring is
  byte-addressed (`packages/tddy-task/src/terminal_capture.rs`, `start_offset`/`replay`/
  `history_before`), with NO line-count or line-window API — hence the operator-chosen daemon
  line-window for the paged fill.
- Precedent for browser persistence: `packages/tddy-terminal-web/src/lib/screenId.ts` keeps the
  screen id in `sessionStorage` (per-tab, survives reload, dies with the tab) with an in-memory
  double in `screenId.test.ts`. Node n1 follows it.
- Step 2b (both records): target TODO above (⚠ partial for both nodes; PageList item keeps the
  file open — no node deletes it). Sibling
  `docs/dev/todo/2026-07-28-terminal-lazy-scroll-up-livekit-transport-unified-surface.md` records
  the same paged-fill + persisted-scroll items (same partial verdict). Typecheck backlog
  (`2026-11-07-terminal-web-does-not-typecheck.md`, `2026-11-07-terminal-package-typecheck-errors.md`,
  14 test-code errors, production `src/` clean): ⚠ DURING — new code must typecheck, gate stays
  excluded. `packages/tddy-task/docs/code-issues/{complexity-terminal-capture-feed,oversized-file-terminal-capture}.md`:
  ⚠ DURING for n2 (adds one capture method; do not grow the file's complexity verdict — new scan
  method goes beside `replay`/`history_before`). `packages/tddy-terminal-rpc/docs/code-issues/`
  (bridge complexity/oversized): ⚠ DURING for n2 (handler change only). No `Claimed by:` in any
  touched package; `packages/tddy-terminal-web` and `packages/tddy-client-web` have no
  `docs/code-issues/` (not analyzed — named, not blocking for web-only seams).
- Verification constraints: 15 GiB free. Web deps absent (`node_modules` missing) — install only
  via `./dev bun run local-registry-install`. Scoped gates only: single Cypress specs,
  `bun test src` per touched package, `cargo build/test -p tddy-task -p tddy-terminal-rpc` for n2
  ONLY after orchestrator go-ahead (requested 2026-12-13, pending).

## Exploration 1: skills, backlog, feature docs, daemon contract — 2026-12-13

**Agent**: parent Read/Grep
**Scope**: `.agents/skills/{pr-stack,deferred-work,tdd,planning}`, `.agents/commands/plan-streak.md`,
`docs/dev/todo/2026-07-28-terminal-native-scrolling-model.md`,
`docs/ft/web/terminal-replay-lazy-scroll.md`,
`packages/tddy-terminal-rpc/docs/terminal-session-service.md`

### Sequence

1. Read plan-streak command + pr-stack/deferred-work/tdd/planning skills — two-pass model, boundary
   contract, Step 2b verdicts, fluent-tests mandate.
2. Read the target TODO, the lazy-scroll feature doc, and the terminal-session-service doc —
   the three open items and the settled wire contract.

### Findings

- The TODO's three items are all browser concerns; the wire side is settled
  (`terminal_session.TerminalSessionService`, one replay/offset implementation). PageList is the
  only daemon-side item and is a design change.
- Feature doc § Out of scope lists exactly items 1 and 3 as future scope; § Decisions records the
  double-buffer as chosen under the no-prepend constraint.

## Exploration 2: merged #term-buffer code — 2026-12-13

**Agent**: parent Read/Grep + `gh pr view`
**Scope**: `packages/tddy-terminal-web/src/{TerminalSession.tsx,model/terminalModelStore.ts,session/useHistoryDoubleBuffer.ts,session/useLiveViewportFollow.ts}`,
`packages/tddy-client-web/src/lib/terminalHistoryLoader.ts`, PRs #1216/#1218/#1219

### Sequence

1. `gh pr view 1216/1218/1219` — all MERGED 2026-12-12 (#1216 10k scrollback + pill, #1219 model
   store + 4-view LRU, #1218 tmux mouse/history).
2. Read the model store, double-buffer hook, viewport-follow hook, loader — State A above.

### Inspected files

#### `packages/tddy-terminal-web/src/model/terminalModelStore.ts`

**Why**: where viewport memory and scrollback budgets live.
**Excerpt**:

```ts
export const LIVE_SCROLLBACK = 10_000;
export const PAGE_SCROLLBACK = 50_000;
export type RememberedViewport = number | "bottom";
```

#### `packages/tddy-terminal-web/src/session/useHistoryDoubleBuffer.ts`

**Why**: the forward fill this plan pages, and the page landing it must remember.
**Excerpt**: `startForwardFill` bounds by `model.offset` (current tip), writes
`model.writePage(chunk.data)`, then `setView("page"); model.page.scrollToBottom()`.

#### `packages/tddy-client-web/src/lib/terminalHistoryLoader.ts`

**Why**: the loader state machine n2 extends.
**Excerpt**: `TerminalHistoryForwardLoader(untilOffset, atOldest)` starts `fromOffset = 0n`;
`createForwardHistoryFetcher(client, {sessionToken, sessionId, terminalId, maxBytes?})` issues one
`getTerminalHistory` per chunk.

### Findings

- Viewport memory exists only for the live pane, only within one page lifetime.
- The fill's transfer waste is real and unbounded: `fromOffset` always starts at `0n`.
- No line-window exists anywhere on the wire; the capture ring cannot count lines today.
