# Changeset: Terminals keep their state in memory; only the four most recent are rendered

**Date**: 2026-12-11
**Status**: 🚧 In Progress
**Type**: Architecture Change
**PR**: [#1219](https://github.com/uppin/tddy-coder/pull/1219) — `feature/term-buffer/view-cap`
**Complexity**: 5 — two web packages plus Storybook and an e2e spec; ordering semantics (a stream that outlives its view, LRU eviction across sessions); the xterm.js terminal detached from and re-attached to the DOM; both feed paths (host-served `GrpcSessionTerminal`, room-carried `TerminalSession`)

## Initial Discovery

[2026-12-11-term-buffer-view-cap-initial-discovery.md](./2026-12-11-term-buffer-view-cap-initial-discovery.md)

## Prerequisites

| Entry | Verdict | Note |
|---|---|---|
| [2026-10-25-web-host-terminal-feed-leftovers-after-snapshot.md](../todo/2026-10-25-web-host-terminal-feed-leftovers-after-snapshot.md) | ✅ Handled here (entry stays open) | This node moved feed consumption out of `TerminalSession` into the store. No dead resume-by-offset plumbing was carried into the store (streams open with snapshots; the store keeps no FROM_OFFSET resume); `onOffsetUpdate` stays because `TerminalSession.cy.tsx` pins it — a reader, not dead plumbing. The entry remains open for its other leftovers. |
| [2026-10-24-reattach-does-not-replay-the-alternate-screen.md](../todo/2026-10-24-reattach-does-not-replay-the-alternate-screen.md) | — Unrelated | Restoring a view re-uses the in-memory model; no reattach replay is involved. |
| [2026-11-07-terminal-web-does-not-typecheck.md](../todo/2026-11-07-terminal-web-does-not-typecheck.md), [2026-11-07-terminal-package-typecheck-errors.md](../todo/2026-11-07-terminal-package-typecheck-errors.md) | ✅ Handled here (entries stay open) | No new `tsc` error was added in `tddy-terminal-web` (14 errors before and after) or `tddy-session-web` (194 before and after, error sets byte-identical). Both entries remain open for their pre-existing errors. |
| `packages/tddy-terminal-web/docs/code-issues/` | — | Never analyzed. |
| Shared file with n2 `tmux-mouse` (#1218, standalone) | ⚠ During | n2 adds `src/engine/xtermTerminalOptions.ts` and makes `xtermEngine.open` construct the xterm `Terminal` from `xtermTerminalOptions(options)`; this node moves that construction out of `open` (the engine is created eagerly). Not a dependency — whichever lands second resolves the conflict, keeping both: the terminal is constructed eagerly **from `xtermTerminalOptions`**. |
| `packages/tddy-session-web/docs/code-issues/oversized-file-session-main-pane.md` | ✅ Handled here (record stays open, unclaimed) | `SessionMainPane.tsx` was not touched and did not grow: the shown-terminal reporting lives in `SessionRuntime` (which already knew `focused` and `activeTerminalId`), exactly the record's preferred mitigation. The record stays open at its measured 512 lines. No record exists for `SessionRuntime.tsx` or `GrpcSessionTerminal.tsx`; this PR grew them by 10 and 9 production lines respectively (426 → 436, 442 → 451 — both under the 500 budget, no record warranted). |

## Affected Packages

- **tddy-terminal-web**: [README.md](../../../packages/tddy-terminal-web/README.md) — terminal model store, view slots (LRU, cap 4), detachable engine, `TerminalSession` as a view
  - [terminal-session.md](../../../packages/tddy-terminal-web/docs/terminal-session.md), [terminal-engine.md](../../../packages/tddy-terminal-web/docs/terminal-engine.md), [xterm-engine.md](../../../packages/tddy-terminal-web/docs/xterm-engine.md)
- **tddy-session-web**: [README.md](../../../packages/tddy-session-web/README.md) — `SessionRuntime`, `GrpcSessionTerminal`, `SessionChildRuntime` hand their terminals to the store and render only granted views
- **tddy-storybook**: over-the-cap story
- **tddy-web**: Storybook e2e spec only

## Related Feature Documentation

- PRD: [docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md](../../ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md)
- [docs/ft/web/session-terminal-tabs.md](../../ft/web/session-terminal-tabs.md), [docs/ft/web/session-drawer.md](../../ft/web/session-drawer.md), [docs/ft/web/terminal-replay-lazy-scroll.md](../../ft/web/terminal-replay-lazy-scroll.md), [docs/ft/web/terminal-package.md](../../ft/web/terminal-package.md)

## Summary

A terminal's model — parsed screen, scrollback, modes, scroll position, the history page — moves into
a store outside React, which also consumes the terminal's feed. A view attaches the model to the page.
At most four views exist across every attached session and tab, chosen least-recently-shown; an
evicted terminal keeps streaming into its model and is restored instantly when shown again.

## Background

Every attached session keeps every pane mounted (`display:none`), each pane two xterm.js terminals
with a WebGL context each; about eight panes exhaust the browser's contexts. Operator decisions
(2026-12-11): LRU, cap 4, evicted terminals keep streaming, a detachable xterm.js terminal holds the
state (no new dependency).

## Responsibility

Owned surface (names final in the contract commit):

- **Detachable engine** — `TerminalEngine` gains `attach(container: HTMLElement): void` and
  `detach(): void`; the xterm.js `Terminal` (and its addons except WebGL) is created when the engine is
  created and parses writes with or without a container. `attach` opens it on first use and re-parents
  its element afterwards, then loads WebGL (DOM fallback as today); `detach` disposes WebGL and removes
  the element from the page, keeping the terminal. `dispose` releases everything. (`src/engine/TerminalEngine.ts`, `src/engine/xtermEngine.ts`.)
- **Terminal model store** — `src/model/terminalModelStore.ts`: `terminalModelKey(sessionId, terminalId)`,
  `TerminalModelStore` with `acquire(key, feed, options) → TerminalModel` (one model per key; a second
  acquire with the same feed reuses it), `release(key)` (closes the feed's stream, disposes engines).
  A `TerminalModel` owns the feed subscription (what `useFeedStream` does today: offset accounting,
  history anchor, pre-ready buffering no longer needed because the engine exists from the start), the
  live and page engines, the history double-buffer state, and the remembered scroll position.
- **View slots** — `src/model/terminalViewSlots.ts`: `TerminalViewSlots` (LRU, `capacity` default `4`,
  `TERMINAL_VIEW_CAP = 4`), `show(key)` marks most-recent and returns the evicted key if any,
  `forget(key)`; hook `useTerminalViewSlot(key, shown): boolean` (granted?). The shown terminal always
  holds a slot.
- **`TerminalSession` as a view** — takes `modelKey` (plus `shown`) and renders its panes only while it
  holds a slot; a lost slot unmounts the view's DOM (engine `detach`), a regained one re-attaches the
  same model and restores the scroll position.
- **Owners** — `GrpcSessionTerminal` and `SessionRuntime` (room-carried Agent pane) acquire their
  terminal's model with their feed and release it when they unmount (tab closed, session detached,
  stream ended), so streaming lifetime is unchanged while rendering follows the slots. `SessionRuntime`
  reports which terminal is shown (focused session + active tab) to the slots.
- **Storybook** — `TerminalViewCap.stories.tsx`: five simulated terminals (n1's `LiveTerminalSimulator`) behind tabs; showing the fifth evicts the first; going back restores it with its scrollback.
- Docs at wrap: lazy-scroll PRD *Live terminal always mounted & streaming* → *always streaming; rendered while among the four most recent*; session-terminal-tabs; terminal-session; terminal-engine / xterm-engine.

## Boundaries

- Does **not** change the live scrollback size, the pill or the simulator (n1 owns them; this node only consumes them).
- Does **not** change tmux (n2), the wire, snapshots or the daemon.
- Does **not** change when streams open or close (attach/detach of sessions, tab close, end of stream) — only when views exist.
- Does **not** merge the two host terminal paths (`openDaemonTerminalFeed` vs `GrpcSessionTerminal`), a separate backlog item.
- No new npm dependency (`@xterm/headless` / `@xterm/addon-serialize` were declined).

## Placement

**Streak:** `#term-buffer` — n3 of 3
**Unit:** stack `live-scrollback` — position 2 of 2 (n1 · **n3**)
**Base:** `feature/term-buffer/live-scrollback` (n1, #1216)
**Why stacked:** its restore test asserts the live scrollback n1 adds survives eviction, and its story runs on n1's simulator.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to
create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` live-scrollback (#1216) | `LIVE_SCROLLBACK` live pane scrollback, `JumpToLivePill` / `useLiveViewportFollow`, `LiveTerminalSimulator` (`scripts/live-terminal-sim/`, imported as `tddy-terminal-web/live-terminal-sim` from Storybook), the live-terminal Cypress driver `cypress/support/drivers/liveTerminalDriver.tsx`, and the gated buffer-text probe (`showBufferTextForTest`) | the model's live engine is built with n1's scrollback; the view keeps rendering n1's pill; tests and the story drive n1's simulator | change the scrollback size, the pill's behaviour, or the simulator's API |

## Draft PR contract

The first push publishes `TerminalEngine.attach/detach` (xterm engine bodies `TODO(view-cap)`),
`terminalModelStore.ts` and `terminalViewSlots.ts` with their full signatures, the `modelKey`/`shown`
props on `TerminalSession`, the owners' acquire/release wiring points, the stories file, and every test
below failing for this node's missing implementation.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** no — `restores a terminal's scrollback and scroll position after eviction` needs n1's live scrollback to hold lines (a behaviour need), and the story runs on n1's simulator. Everything else injects in-memory feeds.
**Concurrent with:** — (#1218 n2 is wave 1)
**Blocks:** nothing
**Waits on:** #1216's `/green` (live scrollback) — test 13

    n1 ⇒ n3      (n2: standalone)

## Scope

- [x] Detachable engine (attach / detach / dispose), WebGL only while attached
- [x] Terminal model store owning feed + engines + history page state
- [x] View slots: LRU, cap 4, shown terminal always holds one
- [x] `TerminalSession` renders only with a slot; restore keeps screen, scrollback, scroll position
- [x] Owners acquire/release with unchanged stream lifetime (host-served panes, room Agent pane, child conversation runtimes)
- [x] No new stream or snapshot on restore
- [x] Over-the-cap Storybook story + e2e spec
- [ ] Docs (at wrap)

## Technical Changes

### State A

- `SessionMainPane.tsx:148-189`: one `SessionRuntime` per attached session, all mounted, background ones `display:none`.
- `SessionRuntime.tsx:300-372`: Agent pane, one `GrpcSessionTerminal` per tab, one `SessionChildRuntime` per child — all mounted, all streaming.
- `GrpcSessionTerminal.tsx`: opens the bidi `StreamSessionTerminalIO` in an effect, builds a `TerminalFeed` (`useMemo` on the stream), renders `TerminalSession`; owns input accounting, refusals, resize replay.
- `TerminalSession.tsx`: two `TerminalView`s (live + page); `useFeedStream` subscribes to `feed.stream.onMessage` and **closes the stream on unmount**; `useHistoryDoubleBuffer` holds fill state in React state.
- `xtermEngine.ts:82-111`: the xterm `Terminal` is created inside `open(container)`; `dispose` disposes it and removes its element.
- `SessionRuntimeRegistryBackgroundTerminals.cy.tsx` pins that background sessions keep streaming.

### State B

- Engine created eagerly; `attach`/`detach` move it on and off the page; WebGL contexts ≤ 2 × 4.
- `TerminalModelStore` (module singleton provided through context so tests inject their own) holds models by `sessionId/terminalId`; owners acquire on mount with their feed and release on unmount.
- `TerminalViewSlots` LRU with capacity 4; `SessionRuntime` calls `show(key)` when a terminal becomes the visible one; `TerminalSession` mounts its view only while granted.
- Restore: re-attach the same engines, re-fit, scroll to the remembered viewport line (or bottom if it was at the bottom).

### Delta

| Package | Change |
|---|---|
| tddy-terminal-web | engine attach/detach; `src/model/terminalModelStore.ts`, `src/model/terminalViewSlots.ts`; `TerminalSession` + `useFeedStream` / `useHistoryDoubleBuffer` re-homed onto the model; the live/page pane pair with their affordances extracted into `src/session/TerminalSessionPanes.tsx`; driver `cypress/support/drivers/terminalViewCapDriver.tsx` |
| tddy-session-web | `SessionRuntime.tsx`, `GrpcSessionTerminal.tsx`, `SessionChildRuntime.tsx`, `SessionMainPane.tsx` (shown-terminal reporting) |
| tddy-storybook | `src/tddy-terminal-web/TerminalViewCap.stories.tsx` |
| tddy-web | `cypress/e2e/terminal-view-cap-stories.cy.ts` |

## Implementation Milestones

- [x] Engine attach/detach + engine contract tests
- [x] Slots (LRU) unit tests
- [x] Store + model own the feed; `TerminalSession` as view; terminal-web acceptance tests
- [x] Session-web owners; session-web acceptance tests
- [x] Story + e2e
- [ ] Docs (at wrap)

## Testing Plan

- **Unit (bun)** — `TerminalViewSlots` LRU order, capacity, the shown key never evicted, `forget`.
- **Cypress component, terminal-web** — real xterm.js through the store, fed by in-memory feeds / n1's simulator driven by `tick()`; counts WebGL renderers via `data-terminal-renderer` and attached elements.
- **Cypress component, session-web** — `SessionMainPane`/`SessionRuntime` with the in-memory RPC backend (`mountWithRpc` + `anInMemoryRpcBackend`), several sessions and tabs, asserting views, stream opens and snapshot requests recorded by the backend.
- **Storybook e2e** — one spec, scoped run.
- No sleeps: state-based waits only.

## Acceptance Tests

**6e approved by the orchestrator, operator AFK — for operator review** (2026-12-12). Every test below fails on the contract commit for this node's missing implementation (the `TODO(view-cap)` surface throws), except the session-web guards marked *guard*, which pass today and must keep passing. Test 9 additionally needs n1's live scrollback (#1216's `/green`) — the behaviour need.

`packages/tddy-terminal-web/src/model/terminalViewSlots.test.ts` (bun):
1. `grants a view to the first four terminals shown`.
2. `evicts the least recently shown terminal when a fifth is shown`.
3. `makes a terminal most recent again when it is shown again`.
4. `never evicts the terminal being shown, even with a capacity of one`.
5. `frees a forgotten terminal's slot without granting it to anybody`.
6. `tells its subscribers when a slot changes hands`.
7. `terminalModelKey` — `tells apart two terminals of one session and the same terminal of two sessions`.

`packages/tddy-terminal-web/src/engine/terminalEngineContract.ts` → run by `cypress/component/TerminalEngineContract.cy.tsx` (*detach and attach*):
8. `keeps parsing output while detached and shows it when attached again`.
9. `parses output written before it is first opened`.
10. `holds a renderer only while attached, and attaches into a new container`.

`packages/tddy-terminal-web/cypress/component/TerminalViewCap.cy.tsx` (driver `cypress/support/drivers/terminalViewCapDriver.tsx`: five owned terminals on n1's simulator, feeds counting subscriptions and closes):
11. `renders only the four most recently shown terminals`.
12. `keeps streaming into a terminal whose view was evicted`.
13. `restores a terminal's scrollback and scroll position after eviction` (needs n1).
14. `restores a view without reopening its stream`.
15. `closes the stream and drops the model when the owner releases it, even without a view`.

`packages/tddy-session-web/cypress/component/SessionTerminalViewCap.cy.tsx` (host-served session with five shell tabs + Agent):
16. `keeps at most four terminal views across a session's tabs` — red: six views.
17. `brings an evicted tab's view back without opening a new stream` — *guard*.
18. `closing a tab closes its stream even while its view is evicted` — *guard*; reads the fake's new `closedTerminalStreams`.
19. `keeps every evicted terminal's stream open` — *guard*.

`packages/tddy-web/cypress/e2e/terminal-view-cap-stories.cy.ts` (Storybook `components/Terminal View Cap`):
20. `restores an evicted terminal with the output it kept receiving`.

Red run on the contract: bun 7/7 new fail (all others pass); engine contract 3 new fail, 20 existing pass; `TerminalViewCap` 5/5 fail; session-web 1 fails, 3 guards pass; Storybook e2e 1/1 fails (Storybook builds with the new exports). The fake change was checked against `SessionTerminalTabsAcceptance`, `SessionTerminalFeedRecoveryAcceptance`, `TerminalInputAckAcceptance` (13/13).

## Technical Debt & Production Readiness

- **#1216's `TerminalSession.tsx` over-budget deferral closed here**
  (`docs/dev/todo/2026-12-12-terminalsession-ts-reached-500-lines.md`, deleted in the same commit):
  this node's work grew the file past the 500-production-line budget, and as the stack's top node
  nothing above it touches the file any more, so the deferral's reason expired. The pane pair with
  their affordances — the todo's named seam — was extracted into
  `src/session/TerminalSessionPanes.tsx` behaviour-unchanged (`TerminalSession.tsx` 529 → 405
  production lines); the terminal-web specs were re-run green on the extraction.

## Decisions & Trade-offs

- **LRU, cap 4, keep streaming** (operator, 2026-12-11).
- **Detachable xterm.js terminal over `@xterm/headless` + serialize** (operator): no dependency, instant restore, no re-serialize; costs an xterm `Terminal` per attached terminal in memory (bounded by n1's 10,000 lines + the page's 50,000).
- **Owners keep stream lifetime** — the store follows the components that already decide when a stream opens and closes; only rendering follows the slots. Keeps this node from changing attach/detach semantics.
- **Owners use `useOwnedTerminalModel(key, feed)`** (acquire on mount, release on unmount); `TerminalSession` takes `modelKey` + `shown`. Without `modelKey` it keeps a private model, so stories and specs that mount it bare keep working.
- **Store and slots come from React context** (`TerminalModelStoreContext`, `TerminalViewSlotsContext`) with module defaults, so tests and stories inject their own.
- **The engine is created eagerly** (writes before `open` are parsed); `attach` / `detach` / `attached` join the `TerminalEngine` interface, so the contract suite pins them for every engine.
- **The in-memory `TerminalSessionService` fake records `closedTerminalStreams`** (its output loop ends when the request half ends, and a `finally` records the close) — test infrastructure this node owns.
- **The session-web screen-content check uses the view, not the text**: the fake's identifying frame is not a snapshot, so the continuity guard never paints it.
- **Complexity 5** is a boundary warning: a capability split (store + restore-on-remount, then the cap) was offered and declined at the streak-map approval because the first half alone changes nothing visible in the app.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

Scoped runs ([G] 2026-12-12, the packages under change only — full workspace is CI's):

- **tddy-terminal-web** — `bun test src` 209/209 (incl. the 7 new slots tests and the 500-line
  budget gate); Cypress component: `TerminalEngineContract` 24/24 (the 3 new detach/attach among
  them), `TerminalViewCap` 5/5, `TerminalSession` 9/9, `TerminalLiveScrollback` 9/9;
  `tsc --noEmit` at the package's 14 pre-existing errors (the known todo), none new.
- **tddy-session-web** — Cypress component: `SessionTerminalViewCap` 4/4 (the red test and the
  three guards), `SessionTerminalTabsAcceptance` 5/5, `SessionTerminalFeedRecoveryAcceptance` 3/3,
  `TerminalInputAckAcceptance` 5/5 (one earlier run of it failed with a transient Electron
  `TypeError: ... timeRemaining` under host load; the single-spec retry passed clean),
  `SessionRuntimeRegistryBackgroundTerminals` 1/1; `tsc --noEmit` identical to the package's
  194 pre-existing errors, none new.
- **tddy-storybook / tddy-web** — the scoped Storybook e2e spec
  (`CYPRESS_SPEC=cypress/e2e/terminal-view-cap-stories.cy.ts bun run cypress:e2e:spec`) 1/1. The
  first run exposed the red-stage story mounting `TerminalSession` outside `UploadProgressProvider`
  (the same thing #1216 fixed for the scroll-mode stories); the story now mounts inside it.
- **Flaky (operator's standing rule: flaky is red) — `TerminalInputAckAcceptance`'s transient
  `TypeError: Cannot read properties of undefined (reading 'timeRemaining')`, root-caused and fixed
  in this PR.** A bare `cy.clock()` fakes `requestIdleCallback` too, and a faked one fires its
  callback without the deadline argument xterm reads (`timeRemaining`) — an idle callback a
  wire-contract test's terminal left pending crosses the test boundary into a clocked test and
  throws there. The repo already carried this exact diagnosis and fix in the four `PrStack*`
  specs (`cy.clock(Date.now(), ["setInterval", "clearInterval"])`); here the four overlay tests
  need only the reveal timer, so they clock `["setTimeout", "clearTimeout"]` through a shared
  `clockForOverlayTests()` helper with the cause written above it. Proven: three consecutive
  single-spec runs, 5/5 each (previously failing roughly one run in two under host load).

## TODO

- [x] Record initial discovery (`2026-12-11-term-buffer-view-cap-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (6e approved by the orchestrator, operator AFK — for operator review)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (scoped: the specs above) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
