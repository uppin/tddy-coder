# Changeset: Page the history forward-fill to the scrollback budget

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — proto/contract change, more than one package, offset-ordering semantics

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-13-term-scroll-paged-history-fill-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

The daemon answers where the last N lines of a terminal's retained capture begin, and the web
history fill fetches only that window. Owns: `TerminalCapture::window_start_offset(max_lines)`
in `tddy-task`, the `window_lines` field + clamp in `GetTerminalHistory`
(`tddy-terminal-rpc` proto + `src/bridge.rs` paging), the regenerated client surface in
`tddy-client-web`, and the loader's window request in `tddy-terminal-web`
(`TerminalHistoryForwardLoader` / `useHistoryDoubleBuffer`).

## Boundaries

- No change to the snapshot contract, replay modes, or `TAIL`/`FROM_OFFSET`.
- No prepend, no single-terminal surface (PageList deferred by operator decision 2026-12-13).
- Does not restore scroll position (n1, `#term-scroll` 1/2, standalone).
- Window unset on the wire = today's behaviour exactly; no fallback path is added anywhere.

## Placement

**Streak:** `#term-scroll` — n2 of 2
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it. n1's restore
works on today's full fill and injects a fetcher double in tests.

## Dependencies

None in this streak. Consumes existing published surface only: `TerminalCapture`'s ring
(`start_offset`, replay/history paging in `src/bridge.rs`), `GetTerminalHistory`'s chunk shape.

## Prerequisites

Open items in [`docs/dev/todo/`](../todo/) this change runs into.

### ⚠ DURING — Terminal native scrolling model — [`2026-07-28-terminal-native-scrolling-model.md`](../todo/2026-07-28-terminal-native-scrolling-model.md)

This node fixes its "Paged forward-fill" item. NOT ✅ RESOLVED HERE, file NOT deleted at wrap:
the PageList item stays open by operator decision (2026-12-13). At wrap, narrow the entry to the
PageList remainder (with n1's narrowing, the entry keeps only that item).

### ⚠ DURING — Terminal lazy scroll-up — LiveKit transport & unified surface — [`2026-07-28-terminal-lazy-scroll-up-livekit-transport-unified-surface.md`](../todo/2026-07-28-terminal-lazy-scroll-up-livekit-transport-unified-surface.md)

Same paged-fill item recorded there. Same treatment: narrowed at wrap, file stays.

### ⚠ DURING — `packages/tddy-task/docs/code-issues/oversized-file-terminal-capture.md`, `complexity-terminal-capture-feed.md`

The new scan lands in `terminal_capture.rs` beside `replay`/`history_before`. Do not worsen
either verdict: keep the scan a single bounded pass over the ring; re-measurement at wrap narrows
or reopens per the deferred-work rules. Neither is claimed.

### ⚠ DURING — `tddy-terminal-web` does not typecheck — [`2026-11-07-terminal-web-does-not-typecheck.md`](../todo/2026-11-07-terminal-web-does-not-typecheck.md)

14 pre-existing test-code errors; production `src/` clean. New/changed web code must typecheck.

## Draft PR contract

First push of this PR (commit 2): `window_lines` on `GetTerminalHistoryRequest` (proto +
regenerated client), `TerminalCapture::window_start_offset` signature, the loader's window
parameter, and the failing tests below. `/green` implements the scan and clamp in the same PR;
it never merges at this state. Cargo go-ahead received 2026-12-13; surface published as commit 2 and shown compiling
(`cargo build/check/clippy -p tddy-task -p tddy-terminal-rpc` clean). Red core: 2 capture
window tests + 1 windowed parity test fail on the stub scan; the wider-than-window pins and
the TS/Cypress window pins pass at the contract commit (the TS wiring is the surface).

## Green wave

**Wave:** 1 of 1
**Greenable independently:** yes — daemon tests use the capture directly; web tests inject a
history-fetcher double
**Concurrent with:** n1 (#term-scroll 1/2, standalone)
**Blocks:** nothing

Real dependency edges: none. n1 and n2 are independent standalone PRs.

## Affected Packages

- **tddy-task**: capture line-window scan
  - [terminal-capture.md](../../packages/tddy-task/docs/terminal-capture.md) — updated at wrap
- **tddy-terminal-rpc**: [terminal-session-service.md](../../packages/tddy-terminal-rpc/docs/terminal-session-service.md) — `GetTerminalHistory` window clamp at wrap
- **tddy-client-web**: regenerated proto client + loader window parameter
- **tddy-terminal-web**: fill requests the `PAGE_SCROLLBACK` window

## Related Feature Documentation

- [PRD-2026-12-13-terminal-paged-history-fill.md](../../docs/ft/web/1-WIP/PRD-2026-12-13-terminal-paged-history-fill.md)
- [terminal-replay-lazy-scroll.md](../../docs/ft/web/terminal-replay-lazy-scroll.md)

## Summary

Add a daemon line-window to `GetTerminalHistory` and have the web fill request exactly the
window the 50,000-line page scrollback retains, instead of the whole capture from offset `0`.

## Background

See PRD. State A: `TerminalHistoryForwardLoader` starts `fromOffset = 0n`
(`packages/tddy-client-web/src/lib/terminalHistoryLoader.ts:95`); `TerminalCapture` is
byte-addressed with no line API (`packages/tddy-task/src/terminal_capture.rs`).

## Scope

- [ ] **Implementation**: capture scan, proto field + clamp, regenerated client, loader window
- [ ] **Testing**: acceptance + unit tests below, all passing; history parity suite stays green
- [ ] **Package Documentation**: updated at wrap (capture + service docs, feature doc)

## Technical Changes

### State A (Current)

- Fill: `0n → model.offset` (current tip), chunk by chunk, `atEnd` terminates.
- `GetTerminalHistoryRequest { session_token, session_id, terminal_id, from_offset,
  until_offset, max_bytes }`; daemon emits one chunk per call from the ring.
- Page retains `PAGE_SCROLLBACK = 50_000` lines; older transferred bytes are discarded by xterm.

### State B (Target)

- `TerminalCapture::window_start_offset(max_lines: u32) -> u64`: absolute offset of the first
  byte of the last `max_lines` lines (escape-boundary safe; ring start when fewer are retained).
- `GetTerminalHistoryRequest.window_lines` (new field, next free number): when non-zero, the
  daemon clamps the effective `from_offset` up to `window_start_offset(window_lines)`.
- Web: the fill constructs its fetcher with `window_lines = PAGE_SCROLLBACK`; the loader's first
  fetch starts at the clamped offset. Content the viewer can reach is unchanged.

### Delta

#### tddy-task

- **New**: `window_start_offset` scan beside `replay`/`history_before` in `terminal_capture.rs`.

#### tddy-terminal-rpc

- **Proto**: `window_lines` on `GetTerminalHistoryRequest`; **bridge**: clamp before paging.

#### tddy-client-web

- **Generated**: regenerated `terminal_session_pb`; **loader**: window parameter threaded to the
  fetcher (`src/lib/terminalHistoryLoader.ts`).

#### tddy-terminal-web

- **Session**: `useHistoryDoubleBuffer` requests the `PAGE_SCROLLBACK` window.

## Implementation Milestones

- [x] Contract surface + failing tests (pass 2, commit 2)
- [x] USER REVIEW — acceptance tests (6e, operator's)
- [ ] Green: capture scan, clamp, loader window; parity suite green
- [ ] Scoped verification: `./test -p tddy-task -p tddy-terminal-rpc`, single web specs

## Testing Plan

**Primary level**: integration at the capture/bridge seam (offsets are the contract), plus the
existing history parity acceptance suite as the no-regression oracle. Fluent-tests style.

### Acceptance Tests

#### tddy-task

- [ ] **Unit**: window start is the first byte of the last N lines, escape-boundary safe
      (`src/terminal_capture.rs` tests)
- [ ] **Unit**: fewer retained lines than N returns the ring's `start_offset`
      (`src/terminal_capture.rs` tests)

#### tddy-terminal-rpc

- [ ] **Integration**: a windowed `GetTerminalHistory` first chunk starts at the window offset
      and reports `at_oldest` only at the true ring start (`tests/terminal_history_parity_acceptance.rs`)
- [ ] **Integration**: no window requested answers byte-identically to today
      (`tests/terminal_history_parity_acceptance.rs`, existing cases stay green)

#### tddy-client-web / tddy-terminal-web

- [ ] **Unit**: the loader's first fetch carries the window and starts from the clamped offset
      (`src/lib/terminalHistoryLoader.test.ts`)
- [ ] **Component**: a fill longer than the window transfers only the window and lands at the
      same newest line (`cypress/component/TerminalHistoryPaging.cy.tsx`)

## Decisions & Trade-offs

- **Daemon counts lines, client keeps bytes**: only the capture can scan retained output without
  transferring it. The wire stays byte-addressed everywhere else.
- **`window_lines` optional, unset = today**: one behaviour, no fallback branch — an old client
  and a new daemon (and vice versa) each get the single defined answer.
- **PageList not in this streak**: operator decision 2026-12-13; the TODO entry is narrowed, not
  deleted, and keeps the reason.

## TODO

- [x] Record initial discovery (`2026-12-13-term-scroll-paged-history-fill-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
