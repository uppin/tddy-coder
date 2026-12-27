# Changeset: Drive tddy-coder over LiveKit from the terminal suites

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — a second client of the RPC-over-LiveKit protocol, and the suites need a LiveKit server
**Snapshot mode:** full
**PR title**: `refactor(e2e): drive tddy-coder over LiveKit from the terminal suites (#e2e-rigs 5/6)`

## Initial Discovery

[2026-12-27-e2e-rigs-livekit-rig-initial-discovery.md](./2026-12-27-e2e-rigs-livekit-rig-initial-discovery.md)

## Summary

The suites serve the terminal from a LiveKit participant inside the test and link 93 workspace libraries. After this change: the program is the participant and the suite is the other one.

## Responsibility

- The rig's own RPC client over a LiveKit data channel, from the third-party `livekit` crates and the wire types. `tddy-livekit` is not linked and does not change.
- `packages/tddy-e2e/livekit` (class `e2e_rig`): one suite, `livekit_terminal_rpc`, against a `tddy-coder` that joined the room in daemon mode. The six tests of `livekit_terminal_rpc` and `terminal_service_livekit` are merged with the union of their assertions.
- What is left of `tddy-e2e` once no suite uses it: the in-process presenters go, and the `rpc_demo` example moves to `tddy-livekit-compat-tests`. Nothing is left then, because n2 moved the script and VM suites, so the crate `tddy-e2e` is removed. The packages below it stay.

## Boundaries

- The other suites of `tddy-livekit-compat-tests`: they test the LiveKit adapter itself, so linking it is their point.
- `tddy-livekit` and `tddy-livekit-testkit`: the server address comes from `LIVEKIT_TESTKIT_WS_URL`, which `scripts/bazel-livekit.sh` sets.

## Placement

**Streak:** `#e2e-rigs` — n5 of 6
**Unit:** stack `coder-rig` — position 3 of 4 (n1 · n4 · **n5** · n6)
**Base:** `feature/e2e-rigs/terminal-rig` (n4)
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** it starts the program with n1's driver and reads screens with n4's part

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 `coder-rig` | `CoderProcess`, the wire types, the class `e2e_rig` | starts the program with LiveKit flags added | change its gRPC start |
| n4 `terminal-rig` | `tddy-e2e-screen` | parses the screens | change the parser |

## Draft PR contract

The first push of this PR, not its deliverable: the LiveKit RPC client, `CoderProcess::joining(room)`, and the two suites on them.

## Green wave

**Wave:** 3 of 4
**Greenable independently:** no — it needs n1's driver and n4's screen part
**Concurrent with:** nothing
**Blocks:** n6

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4 ⇒ n5 ⇒ n6      (n2, n3: standalone)

## Prerequisites

### ✅ RESOLVED HERE — rename the Rust `*_ghostty_virtual_terminal_e2e` tests — `2026-11-08-rename-rust-ghostty-virtual-terminal-e2e-tests.md`

n4 dropped the gRPC test with that name and this node the LiveKit one, which is all the entry asks. The entry is deleted.

## Technical Changes

### State A (Current)

The suites serve the terminal from a LiveKit participant inside the test and link 93 workspace libraries.

### State B (Target)

The program is the participant and the suite is the other one.

## Acceptance Tests

- `packages/tddy-e2e/livekit/tests/livekit_terminal_rpc.rs` — 3 tests: keys lead the workflow, a long text is echoed whole, every participant has a terminal of its own
- `packages/tddy-e2e/livekit/src/chunks.rs` — 3 unit tests of the messages that travel in parts

## Scope

- [x] **Implementation**: the responsibilities above
- [x] **Testing**: every suite named above passes
- [x] **Measured**: workspace libraries each moved suite links, and the minutes to rebuild and relink after a change in `tddy-core`, before and after
  - Crates of this repository a LiveKit terminal suite links: 93 before, 3 after (`cargo tree -e normal,dev`). Rebuild times were measured for the gRPC terminal suites (n4): no gain after a change in `tddy-core`, because the program under test is rebuilt either way. Not measured again here.
- [x] **Package Documentation**: `docs/dev/guides/testing.md` and the package's `README.md`

## Decisions & Trade-offs

_Recorded in the PR under `## Decisions`._

## TODO

- [x] Record initial discovery (`2026-12-27-e2e-rigs-livekit-rig-initial-discovery.md`)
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
