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
- The terminal suites as clients of the program: `grpc_terminal_rpc`, `grpc_terminal_clients` (concurrent, resizing and returning clients) and `grpc_terminal_snapshot`. Duplicates among the seven old files are merged with the union of their assertions.
- `own_terminal`: `tddy-coder` in a pseudo-terminal, in place of `pty_full_workflow` and `pty_clarification`.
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

The gRPC one is gone: its assertions are in `keys_lead_the_workflow_from_question_to_question`. n5 renames the LiveKit one and closes the entry.

## Technical Changes

### State A (Current)

The suites serve `TerminalServiceVirtualTui` from a thread of the test.

### State B (Target)

They read the terminal the program serves.

## Acceptance Tests

- `packages/tddy-e2e/coder/tests/grpc_terminal_rpc.rs` — 5 tests
- `…/grpc_terminal_clients.rs` — 3 tests
- `…/grpc_terminal_snapshot.rs` — 2 tests; the mouse one starts the program with `--mouse`
- `…/own_terminal.rs` — 2 tests
- `packages/tddy-tui-testkit/tests/large_echo_direct.rs` — the in-process test
- `packages/tddy-e2e/screen/tests/resize_encoding.rs` — the 2 encoding tests

## Scope

- [x] **Implementation**: the responsibilities above
- [x] **Testing**: every suite named above passes
- [ ] **Measured**: workspace libraries each moved suite links, and the minutes to rebuild and relink after a change in `tddy-core`, before and after
- [x] **Package Documentation**: `docs/dev/guides/testing.md` and the package's `README.md`

- [x] **Dependencies**: `termwright` and the 33 other third-party crates only it needed leave `Cargo.lock`, with the two Bazel annotations and the patch that existed for them

## Decisions & Trade-offs

_Recorded in the PR under `## Decisions`._

## TODO

- [x] Record initial discovery (`2026-12-27-e2e-rigs-terminal-rig-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] PRD: none — test and build structure only, no product requirement changes
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
