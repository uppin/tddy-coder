# Changeset: Drive tddy-coder's terminal over gRPC from the terminal suites

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — two packages, and timing-sensitive terminal streams move across a process boundary
**Snapshot mode:** full
**PR title**: `refactor(e2e): drive tddy-coder's terminal over gRPC from the terminal suites (#e2e-rigs 4/6)`

## Initial Discovery

[2026-12-27-e2e-rigs-terminal-rig-initial-discovery.md](./2026-12-27-e2e-rigs-terminal-rig-initial-discovery.md)

## Summary

The suites serve `TerminalServiceVirtualTui` from a thread of the test. After this change: they read the terminal the program serves.

## Responsibility

- `packages/tddy-e2e/screen` (`tddy-e2e-screen`, class `e2e_rig`): `screen_parser` and `input_encoding`, which need no workspace crate. `tddy-tui-testkit` re-exports both, so its users do not change.
- `tddy_e2e_wire::terminal`, `CoderProcess::terminal()` and `.mouse()`.
- `pty_full_workflow`, its screen read from the program's own terminal, and `pty_clarification`, which starts `tddy-demo` in a PTY.
- `grpc_terminal_rpc`, `grpc_reconnect_acceptance`, `grpc_concurrent_resize`, `virtual_tui_sessions` and `virtual_tui_snapshot` as clients of the program.
- `virtual_tui_large_echo_char_by_char_direct_vt100`, in-process by design, moves to `packages/tddy-tui-testkit/tests/`; `rpc_frontend_resize` moves to the tests of the screen part.

## Boundaries

- The LiveKit suites (n5).
- The behaviour of the virtual terminal.

## Placement

**Streak:** `#e2e-rigs` — n4 of 6
**Unit:** stack `coder-rig` — position 2 of 4 (n1 · **n4** · n5 · n6)
**Base:** `feature/e2e-rigs/coder-rig` (n1)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its suites run on n1's `CoderProcess` and wire types

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `coder-rig` | `CoderProcess`, the wire crate, the class `e2e_rig` | every suite starts its program with it; the terminal's types join the wire crate | change how the program is started or announced |

## Draft PR contract

The first push of this PR, not its deliverable: the screen part, `CoderProcess::terminal()` and `.mouse()`, and the six suites on them, failing until those are implemented.

## Green wave

**Wave:** 2 of 4
**Greenable independently:** no — every suite exercises n1's `CoderProcess`
**Concurrent with:** nothing
**Blocks:** n5, n6

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4 ⇒ n5 ⇒ n6      (n2, n3: standalone)

## Prerequisites

### ⚠ DURING — rename the Rust `*_ghostty_virtual_terminal_e2e` tests — [`2026-11-08-rename-rust-ghostty-virtual-terminal-e2e-tests.md`](../todo/2026-11-08-rename-rust-ghostty-virtual-terminal-e2e-tests.md)

This node renames the gRPC one. n5 renames the LiveKit one and closes the entry.

## Technical Changes

### State A (Current)

The suites serve `TerminalServiceVirtualTui` from a thread of the test.

### State B (Target)

They read the terminal the program serves.

## Acceptance Tests

- `packages/tddy-e2e/coder/tests/grpc_terminal_rpc.rs` — its 8 gRPC tests
- `…/pty_full_workflow.rs`, `…/pty_clarification.rs` — 1 each
- `…/grpc_reconnect_acceptance.rs`, `…/grpc_concurrent_resize.rs`, `…/virtual_tui_sessions.rs` — 1 each
- `…/virtual_tui_snapshot.rs` — both tests; the mouse one starts the program with `--mouse`
- `packages/tddy-tui-testkit/tests/large_echo_direct.rs` — the in-process test
- `packages/tddy-e2e/screen/tests/resize_encoding.rs` — the 2 encoding tests

## Scope

- [ ] **Implementation**: the responsibilities above
- [ ] **Testing**: every suite named above passes
- [ ] **Measured**: workspace libraries each moved suite links, and the minutes to rebuild and relink after a change in `tddy-core`, before and after
- [ ] **Package Documentation**: `docs/dev/guides/testing.md` and the package's `README.md`

## Decisions & Trade-offs

_Recorded in the PR under `## Decisions`._

## TODO

- [x] Record initial discovery (`2026-12-27-e2e-rigs-terminal-rig-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] PRD: none — test and build structure only, no product requirement changes
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] Decision recorded — acceptance tests self-reviewed against this changeset
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
