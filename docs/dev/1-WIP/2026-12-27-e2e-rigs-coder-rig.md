# Changeset: Drive the tddy-coder program from the workflow suites instead of linking it

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 3 — two new packages, a spawned process driven over gRPC and stdio, two new classes in the dependency guard
**Snapshot mode:** full
**PR**: [#1450](https://github.com/uppin/tddy-coder/pull/1450)
**PR title**: `refactor(e2e): drive the tddy-coder program from the workflow suites instead of linking it (#e2e-rigs 1/6)`

## Initial Discovery

[2026-12-27-e2e-rigs-coder-rig-initial-discovery.md](./2026-12-27-e2e-rigs-coder-rig-initial-discovery.md)

## Summary

`tddy-e2e/src/lib.rs` builds a `Presenter` and a tonic server on threads of the test process. Each suite links 90 workspace libraries and 555 third-party crates. After this change: the suites start the program Bazel built once and speak its gRPC and stdio protocols. A rig links the wire crate and third-party crates, nothing else of ours.

## Responsibility

- `packages/tddy-e2e/wire` (`tddy-e2e-wire`, class `wire_protocol`): the client types of `tddy.v1.TddyRemote` and the RPC envelope, generated from the `.proto` files of `tddy-service` and `tddy-rpc`. It depends on no workspace crate.
- `packages/tddy-e2e/coder` (`tddy-e2e-coder`, class `e2e_rig`): `CoderProcess`, which starts `tddy-coder --agent stub --grpc 0`, waits for the address it announces and stops it on drop; and the suites `grpc_clarification`, `grpc_full_workflow` and `stdio_remote_control_acceptance` as its clients.
- The classes `wire_protocol` and `e2e_rig` in `tools/flat-dependencies` (operator rule, 2026-12-27): the Rust edges of a rig point only to wire-protocol targets and to other rig packages, and the programs it drives are its runfiles. A crate's `:api`, a library, a library for tests and a transport crate are all refused: a test that needs one is an integration test and is named and placed as one.
- The rig's own stdio client: the frames of `tddy-stdio` spoken from the wire types, so the program is met by a second implementation of its protocol.

## Boundaries

- The suites that read a screen, `pty_full_workflow` and `pty_clarification` among them (n4), the LiveKit suites (n5), the script and VM suites (n2) and CI (n6).
- No flag, RPC or log line is added to `tddy-coder`. One product fix is in scope, because the rig exposed it: `--grpc` in the full workflow serves `TddyRemote` from the view factory, as stdio and LiveKit do, so a client that connects after a question was asked is told it.

## Placement

**Streak:** `#e2e-rigs` — n1 of 6
**Unit:** stack `coder-rig` — position 1 of 4 (**n1** · n4 · n5 · n6)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** n4 and n5 start their program with this node's `CoderProcess` and use its wire types

## Dependencies

None. This is a stack root.

## Draft PR contract

The first push of this PR, not its deliverable: `tddy_e2e_wire::{remote, envelope}`; `tddy_e2e_coder::{a_coder, CoderProcess, RemoteStream, WorkflowRun}` and its `stdio` client; the guard's class names. Failing first: the three suites on `CoderProcess`, the stdio client's unit tests, and the guard tests for `wire_protocol` and `e2e_rig`.

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — its suites need only its own driver and the existing program
**Concurrent with:** n2, n3
**Blocks:** n4, n5, n6

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4 ⇒ n5 ⇒ n6      (n2, n3: standalone)

## Prerequisites

### ⚠ DURING — `grpc_full_workflow` fails on macOS and flakes on CI — [`2026-10-18-grpc-full-workflow-fails-on-macos-and-flakes-on-ci.md`](../todo/2026-10-18-grpc-full-workflow-fails-on-macos-and-flakes-on-ci.md)

The moved suite waits for the `WorkflowComplete` event itself instead of counting 100 ms polls, which is what the entry asks for. It also asks for a macOS run, which this host cannot give, so the entry is narrowed and not resolved.

## Technical Changes

### State A (Current)

`tddy-e2e/src/lib.rs` builds a `Presenter` and a tonic server on threads of the test process. Each suite links 90 workspace libraries and 555 third-party crates.

### State B (Target)

The suites start the program Bazel built once and speak its gRPC and stdio protocols. A rig links the wire crate and third-party crates, nothing else of ours.

## Acceptance Tests

- `packages/tddy-e2e/coder/tests/grpc_clarification.rs` — `clarification_flow_submit_answer_select_workflow_completes`
- `packages/tddy-e2e/coder/tests/grpc_full_workflow.rs` — `full_workflow_with_clarification_completes`, `full_workflow_asserts_each_state_transition`
- `packages/tddy-e2e/coder/tests/stdio_remote_control_acceptance.rs` — both tests, unchanged in what they prove
- `packages/tddy-e2e/coder/src/stdio.rs` — 5 unit tests of the rig's stdio client: how a call opens and continues, frames cut anywhere, the closing response, an error, bytes that are no frame
- `tools/flat-dependencies/guard_test.py` — a rig on a deep module, on an `:api`, on a library, on a library for tests and on a wiring node is a problem; a rig on a wire-protocol target and on another rig is not; a wire-protocol target on anything of ours is a problem

## Scope

- [x] **Implementation**: the responsibilities above
- [x] **What the move leaves behind in `tddy-e2e`**: `spawn_presenter_with_grpc` goes (no suite calls it), and so does every dependency nothing there uses any more, `tddy-stdio` first
- [x] **References**: the comment in `packages/tddy-index-daemon/tests/dual_transport_acceptance.rs`, `docs/dev/guides/ci.md`, `docs/ft/coder/grpc-remote-control.md` and the TODO entry name the moved suites
- [x] **Policy**: the two classes in the table of `docs/dev/guides/flat-dependencies.md`
- [ ] **Testing**: every suite named above passes
- [ ] **Measured**: workspace libraries each moved suite links, and the minutes to rebuild and relink after a change in `tddy-core`, before and after
- [x] **Package Documentation**: `docs/dev/guides/testing.md` and the package's `README.md` (`packages/tddy-e2e` has no README; `coder/README.md` and `wire/README.md` describe the rig)

## Decisions & Trade-offs

_Recorded in the PR under `## Decisions`._

## TODO

- [x] Record initial discovery (`2026-12-27-e2e-rigs-coder-rig-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] PRD: none — test and build structure only, no product requirement changes
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Run the touched packages' tests — verify 100% pass (the rig, wire and guard suites pass; `packages/tddy-e2e` targets were built and linted, not run)
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Linting and formatting
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
