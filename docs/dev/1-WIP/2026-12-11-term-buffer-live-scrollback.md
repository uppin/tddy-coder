# Changeset: The live terminal keeps a bounded scrollback you can wheel through

**Date**: 2026-12-11
**Status**: 🚧 In Progress
**Type**: Feature
**PR**: [#1216](https://github.com/uppin/tddy-coder/pull/1216) — `feature/term-buffer/live-scrollback`
**Complexity**: 4 — three packages (tddy-terminal-web, tddy-storybook, tddy-web e2e spec); scroll-state ordering against streaming output; Cypress component + Storybook e2e tests

## Initial Discovery

[2026-12-11-term-buffer-live-scrollback-initial-discovery.md](./2026-12-11-term-buffer-live-scrollback-initial-discovery.md)

## Prerequisites

Open items in [`docs/dev/todo/`](../todo/) and code issues this change runs into.

| Entry | Verdict | Note |
|---|---|---|
| [2026-07-28-terminal-native-scrolling-model.md](../todo/2026-07-28-terminal-native-scrolling-model.md) | ⚠ During | Its premise "live `scrollback: 0`" ends here; none of its three items (persisted scroll position, daemon PageList emulator, paged forward-fill) is fixed. Update the entry's opening paragraph at wrap so it no longer says the live terminal has no scrollback. |
| [2026-08-29-mobile-terminal-touch-two-gaps-left-open.md](../todo/2026-08-29-mobile-terminal-touch-two-gaps-left-open.md) | ⚠ During | A touch drag on the normal screen now scrolls the live terminal's own scrollback (the `viewport` route finally has something to move). The entry's gap (no touch trigger for the forward fill) stays open. |
| [2026-11-07-terminal-web-does-not-typecheck.md](../todo/2026-11-07-terminal-web-does-not-typecheck.md), [2026-11-07-terminal-package-typecheck-errors.md](../todo/2026-11-07-terminal-package-typecheck-errors.md) | ⚠ During | Add no new `tsc` error in `tddy-terminal-web`. |
| `packages/tddy-terminal-web/docs/code-issues/` | — | Does not exist: the package has never been analyzed (not the same as clean). |

## Affected Packages

- **tddy-terminal-web**: [README.md](../../../packages/tddy-terminal-web/README.md) — live pane scrollback, the jump-to-live pill, the live terminal simulator (dev/test tool beside `scripts/wheel-tui/`)
  - [terminal-session.md](../../../packages/tddy-terminal-web/docs/terminal-session.md) — *What the component still owns*: live scrollback, pill
  - [xterm-engine.md](../../../packages/tddy-terminal-web/docs/xterm-engine.md) — no engine change expected; check its scrollback note
- **tddy-storybook**: [README.md](../../../packages/tddy-storybook/README.md) — scroll-mode and full-screen-mode stories
- **tddy-web**: Storybook e2e spec only (`cypress/e2e/`)

## Related Feature Documentation

- PRD: [docs/ft/web/1-WIP/PRD-2026-12-11-terminal-live-scrollback.md](../../ft/web/1-WIP/PRD-2026-12-11-terminal-live-scrollback.md)
- [docs/ft/web/terminal-replay-lazy-scroll.md](../../ft/web/terminal-replay-lazy-scroll.md), [docs/ft/web/web-terminal.md](../../ft/web/web-terminal.md), [docs/ft/web/terminal-package.md](../../ft/web/terminal-package.md)

## Summary

The live terminal pane keeps 10,000 lines of normal-screen scrollback, so the wheel scrolls it
natively. A scrolled-up viewport stays put while output streams in, with a "Jump to live ↓" pill until
the operator returns to the bottom. Storybook gets a live terminal simulator and stories for the
scroll and full-screen modes, each covered by a Storybook e2e spec.

## Background

The live pane is pinned at `scrollback: 0` — a ghostty-era mitigation for duplicate panes — so a
shell or an inline program cannot be scrolled from the browser except through the grey history page.
xterm.js never pushes alternate-screen content into scrollback, and Claude runs on the alternate
screen, so a bounded normal-screen scrollback is safe for the agent. The operator chose 10,000 lines
and "stay put + jump pill" (2026-12-11).

## Responsibility

- The live `TerminalView` in `TerminalSession` is constructed with `LIVE_SCROLLBACK = 10_000`.
- Scrolled-up detection on the live pane and the **"Jump to live ↓"** pill (`data-testid="jump-to-live"`): shown while the viewport is above the bottom, click → `scrollToBottom`, hidden at the bottom. Typing returns to the bottom (xterm.js `scrollOnUserInput`, default on — pinned by a test).
- The **live terminal simulator** — `packages/tddy-terminal-web/scripts/live-terminal-sim/liveTerminalSimulator.ts`: a dev/test tool (not product code, like `scripts/wheel-tui/`) that produces a `TerminalFeed` whose output advances one step per `tick()`; modes `scroll` (numbered normal-screen log lines) and `fullscreen` (alternate screen + SGR mouse tracking, repainting a frame per tick and showing the wheel reports it received). A timer driver (`start(intervalMs)` / `stop()`) is for stories only; tests drive `tick()`.
- Storybook stories `components/Terminal Scroll Modes`: **ScrollMode**, **FullScreenMode**, both on the simulator running on its timer.
- Storybook e2e spec for the two stories.
- Feature doc updates at wrap: lazy-scroll PRD *Decisions* (reverse *Live `scrollback: 0`*), web-terminal *Connected Terminal UX*.

## Boundaries

- Does **not** change the grey history page, its forward fill or its affordances (beyond what the
  scrollback makes possible) — it stays for output older than the live buffer.
- Does **not** touch tmux, the daemon, the capture ring, the history RPC or the snapshot (n2 owns tmux).
- Does **not** hold terminal state outside the component, cap rendered views, or add engine
  attach/detach (n3 `view-cap`).
- Does **not** add the macOS Option-drag selection option (n2 `tmux-mouse` owns that engine option).
- No new npm dependency.

## Placement

**Streak:** `#term-buffer` — n1 of 3
**Unit:** stack `live-scrollback` — position 1 of 2 (**n1** · n3)
**Base:** `master`
**Why stacked:** n3 `view-cap` consumes this node's simulator (surface) and its restore test exercises this node's bounded scrollback (behaviour), so n3 sits on top.

## Dependencies

This PR depends on no other node of the streak.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| — | — | — | — |

## Draft PR contract

The first push of this PR publishes:
- `LIVE_SCROLLBACK` exported from `TerminalSession.tsx`, the live `TerminalView` wired to it; the
  pill component `src/session/JumpToLivePill.tsx` and its hook `src/session/useLiveViewportFollow.ts`
  with their real signatures, bodies `// TODO(live-scrollback): implement`.
- `LiveTerminalSimulator` with its full public API (`constructor({ mode, cols, rows })`, `feed`,
  `tick(steps?)`, `start(intervalMs)`, `stop()`, `wheelReports`) — bodies `TODO(live-scrollback)`.
- The stories file and the e2e spec, and every acceptance and unit test below, failing because of
  this node's missing implementation.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — every test mounts this node's own `TerminalSession` on the simulator's in-memory feed; nothing of another node is exercised.
**Concurrent with:** n2 `tmux-mouse` (standalone; PR number added when cut)
**Blocks:** n3 `view-cap` (its restore test needs the live scrollback to hold lines; its over-the-cap story runs on the simulator)

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n3      (n2: standalone)

## Scope

- [x] Live pane scrollback 10,000 lines (normal screen)
- [x] Jump-to-live pill: shown while scrolled up, hidden at the bottom, click and typing return to the bottom
- [x] Viewport stays put while output streams in
- [x] Alternate screen: no scrollback, wheel still reported to a mouse-tracking program (regression guard)
- [x] "Load earlier output" still offered and still fills the page
- [x] The hidden test probes serialize only a bounded tail of the buffer (`getBufferText(maxLines)`, the last 1,000 lines, every 200 ms) — the planned `showBufferTextForTest` gate was superseded, see Decisions (today `useTerminalMirrors` serialized every terminal's whole buffer in production, which a 10,000-line scrollback turns into a real cost: a probe run with it ungated took 23 minutes for one test)
- [x] Live terminal simulator (scroll + full-screen modes), tick-driven, with a timer driver for stories
- [x] Storybook ScrollMode + FullScreenMode stories
- [x] Storybook e2e spec for both stories
- [ ] Feature + package doc updates (at wrap, per the changeset workflow)

## Technical Changes

### State A

- `TerminalView` defaults `scrollback = 0` (`src/TerminalView.tsx:51`); `TerminalSession` renders the live view without a `scrollback` prop and the page view with `PAGE_SCROLLBACK = 50000` (`TerminalSession.tsx:59`, `:288`).
- xterm.js routes the wheel itself (`xtermEngine.ts` header; lazy-scroll PRD *The emulator owns wheel routing*): report to a mouse-tracking program, arrows on the alternate screen, viewport scroll on the normal screen — the last a no-op on the live pane because it has no scrollback.
- The handle already exposes `getViewportTop`, `getScrollbackLength`, `scrollToBottom`, `onScroll` (`src/terminal/types.ts:27,75–95`).
- `useHistoryDoubleBuffer` offers *Load earlier output* / *View history* on the live pane and hides them while `tuiOwnsNavigation`.
- `scripts/wheel-tui/wheelTuiApp.ts` is a pure bytes-in/bytes-out test TUI used by `cypress/support/drivers/wheelTuiSessionDriver.tsx` through a fake `TerminalFeed`.
- Storybook: `packages/tddy-storybook/src/tddy-terminal-web/Terminal.stories.tsx` (`components/Terminal`: Default, WithContent, ColorPalette, LiveKit*); e2e `packages/tddy-web/cypress/e2e/terminal-stories.cy.ts` checks the first three render.

### State B

- Live view constructed with `scrollback: LIVE_SCROLLBACK` (10,000). Normal-screen output scrolls off into it; the alternate screen keeps none.
- `useLiveViewportFollow(termRef)` reads `viewportTop` vs `scrollbackLength` on every scroll and after every parsed write and reports `scrolledUp`; `JumpToLivePill` renders while `scrolledUp` and calls `scrollToBottom` on click. Positioned bottom-right of the live pane, above the canvas (inline z-index, per the pane stacking note in `terminal-session.md`).
- `LiveTerminalSimulator` — deterministic, step-driven:
  - `scroll` mode: each tick writes one numbered line (`line 0001 …`) on the normal screen.
  - `fullscreen` mode: on first tick enters the alternate screen with `1002`+`1006` tracking; each tick repaints a frame (`frame N`), and parses SGR wheel reports written to its stream, showing `wheel up: U down: D` on screen and exposing `wheelReports`.
  - `feed` is a `TerminalFeed` (no `history`), `send` routes input into the simulator.
- Stories `TerminalScrollModes.stories.tsx`: ScrollMode and FullScreenMode, each a `TerminalSession` on a simulator started at a fixed interval.

### Delta

| Package | Change |
|---|---|
| tddy-terminal-web | `TerminalSession.tsx` (live scrollback, pill), new `src/session/JumpToLivePill.tsx`, `src/session/useLiveViewportFollow.ts`; new `scripts/live-terminal-sim/liveTerminalSimulator.ts` (+ bun unit test); new driver `cypress/support/drivers/liveScrollbackDriver.tsx`; docs |
| tddy-storybook | new `src/tddy-terminal-web/TerminalScrollModes.stories.tsx` |
| tddy-web | new `cypress/e2e/terminal-scroll-modes-stories.cy.ts` |

## Implementation Milestones

- [x] Simulator implemented; its unit tests pass
- [x] Live scrollback wired; scroll tests pass
- [x] Pill + follow hook; pill tests pass
- [x] Stories render; e2e spec passes (scoped single spec)
- [ ] Docs updated (at wrap, per the changeset workflow)

## Testing Plan

- **Level:** Cypress component tests on a real `TerminalSession` + xterm.js fed by the simulator's in-memory feed (no RPC, no LiveKit — cheap transport per repo rules); a bun unit test for the simulator's byte output; one Storybook e2e spec per story.
- **No sleeps.** Tests advance the simulator with `tick()`; the timer driver is exercised only in stories, and the e2e spec waits on rendered state (`cy.contains` the line number / frame number), never a fixed delay.
- **Coverage:** normal screen (scroll, stay put, pill, typing), alternate screen (no scrollback, wheel to program), history page still offered.

## Acceptance Tests

**6e approved by the orchestrator, operator AFK — for operator review** (2026-12-12). Every test below fails on the contract commit because this node's implementation is missing (the simulator throws `TODO(live-scrollback)`; the live pane has no scrollback; the pill renders nothing). Validated before committing with a scratch simulator and the scrollback wired temporarily (both reverted): tests 1, 2, 4, 7, 8, 9 then pass, 5 and 6 fail only on the missing pill, and 3 exposed a test defect (the terminal's grid report counted as program input) fixed by making the simulator consume that report as the PTY bridge does (test 13) — so each test fails for this node's reasons and none was weakened.

`packages/tddy-terminal-web/cypress/component/TerminalLiveScrollback.cy.tsx` (driver `cypress/support/drivers/liveTerminalDriver.tsx`):
1. `keeps normal-screen output that scrolled off the screen as scrollback` — every line above the screen is kept.
2. `keeps at most ten thousand lines of scrollback` — `LIVE_SCROLLBACK + 200` lines → scrollback length is exactly `LIVE_SCROLLBACK`; runs with `showBufferTextForTest` off, as production does.
3. `scrolls the live terminal into its scrollback when the operator scrolls back over the normal screen` — viewport moves up, nothing reaches the program (the grid report excepted, which the PTY bridge consumes), the live pane stays in front.
4. `keeps a scrolled-up viewport where it is while output keeps arriving`.
5. `shows Jump to live while scrolled up and hides it at the bottom`.
6. `returns to the bottom when Jump to live is clicked`.
7. `returns to the bottom when the operator types`.
8. `keeps no scrollback on the alternate screen and reports the wheel to a mouse-tracking program` — regression guard.
9. `still offers Load earlier output on the normal screen when the feed serves history` — regression guard.

`packages/tddy-terminal-web/src/liveTerminalSimulator.test.ts` (bun — under `src/` so `bun test src` / CI picks it up):
10. `writes one numbered line per tick in scroll mode`.
11. `enters the alternate screen with SGR mouse tracking on the first tick in fullscreen mode`.
12. `counts SGR wheel reports sent to it and shows the count on its next frame`.
13. `does not pass the terminal's grid report to the program as input`.

`packages/tddy-web/cypress/e2e/terminal-scroll-modes-stories.cy.ts` (run scoped: `CYPRESS_SPEC=cypress/e2e/terminal-scroll-modes-stories.cy.ts bun run cypress:e2e:spec`):
14. `ScrollMode story keeps adding lines and scrolling back shows Jump to live`.
15. `FullScreenMode story keeps repainting and the wheel reaches the program`.

Red run on the contract: bun 4/4 new tests fail (198 others pass); Storybook e2e 2/2 fail (no terminal rendered — the simulator throws); component spec 9/9 fail.

## Technical Debt & Production Readiness

_(populated during development)_

## Decisions & Trade-offs

- **Deviation from the planned probe gate, and from the 2026-10-25 memo-only decision** (orchestrator, 2026-12-12): the scope's "the hidden test probes serialize the whole buffer only when `showBufferTextForTest` is set" is implemented instead as a **bounded tail** — `useTerminalMirrors` serializes the last 1,000 lines of each buffer (`BUFFER_TEXT_TAIL_LINES`, read through the engine's new `readLastLines(count)` and the handle's `getBufferText(maxLines)`), memoized by content revision, on every mount regardless of the flag. This supersedes both the planned gate and [2026-10-25-terminal-buffer-text-poll-cpu.md](../../../packages/tddy-web/docs/changesets/2026-10-25-terminal-buffer-text-poll-cpu.md)'s memo-only choice: the memo alone re-serializes the whole buffer on every revision bump, which with a 10,000-line live scrollback froze a probe run for 23 minutes, while a flag gate empties the probes of every mount that does not set it (five `tddy-session-web` component specs read them through `GrpcSessionTerminal`/`SessionMainPane`) and threads a test-only switch into production behavior. The bounded tail keeps the per-revision cost fixed with no test-only branch. The engine change (`readLastLines`) supersedes the xterm-engine note's "no engine change expected".
- **10,000 lines, live pane only** (operator, 2026-12-11). The page terminal keeps 50,000 for the forward fill.
- **Accepts duplicate frames from inline normal-screen TUIs** in the scrollback — the alternate screen (Claude, tmux, vim) never contributes, which is why the old `scrollback: 0` mitigation is no longer needed for the agent.
- **Simulator lives in `tddy-terminal-web/scripts/`** beside `wheel-tui`, not in `tddy-storybook/test-utils` (which is the bun DOM preload): Cypress drivers in this package and Storybook stories both import it, and it ships in no bundle.
- **Pill over auto-follow** (operator: stay put + jump pill).
- **Scroll-back is driven by the one-finger drag in tests.** A synthetic desktop `wheel` event does not move xterm.js 6's viewport under Cypress (probed 2026-12-12: `.xterm-screen`, `.xterm-scrollable-element`, `.xterm`, `.xterm-viewport`, each with `Event` and `WheelEvent`), so the viewport tests use the drag gesture, whose normal-screen route calls the same viewport scroll. The desktop wheel's normal-screen route is xterm.js's own and needs no code here; verify it by hand in the ScrollMode story. The full-screen wheel (reported to the program) is driven by a synthetic wheel as `TerminalWheelToTuiAcceptance` already does.
- **No `fixedViewportGrid` in the driver**: it switches the touch routes off; assertions read the row count from the live scrollbar probe instead.
- **The simulator is exported** as `tddy-terminal-web/live-terminal-sim` (a package `exports` subpath) so Storybook can import it; it is still a dev/test tool under `scripts/`, not part of the package's `src` surface.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

## TODO

- [x] Record initial discovery (`2026-12-11-term-buffer-live-scrollback-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (6e approved by the orchestrator, operator AFK — for operator review)
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (scoped: the specs above, `bun test` of the simulator) — verify 100% pass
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
