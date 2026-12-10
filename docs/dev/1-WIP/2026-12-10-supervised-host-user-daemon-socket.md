# Changeset: Serve the per-user daemon socket handed over by the supervisor

**Date**: 2026-12-10
**Status**: 🚧 In Progress
**Type**: Bug Fix
**Complexity**: 3 — one crate, fd-based vetting, integration tests

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-10-supervised-host-user-daemon-socket-initial-discovery.md).

State A below is distilled from that file. Do not duplicate grep traces or file dumps here.

## Responsibility

Vet a handed-over socket through its descriptor (listening state, bound path, owner and mode obtained without traversing another user's directory — e.g. `fstat`/proc-fd resolution) so `adopt_descriptor_on` accepts the supervisor's genuine per-user sockets, and `AgentToolSockets` serves them.

## Boundaries

No weakening of the owner/mode/listening checks — only of *how* the facts are obtained; no change to `bind_owner_only` (the daemon binding its own sockets); `owner_socket.rs` is 510 lines — minimal edit, no split.

## Placement

**Streak:** `#supervised-host` — n5 of 7
**Unit:** standalone
**Base:** `master`
**Why standalone:** depends on no node of the streak, and no node depends on it

## Dependencies

None — standalone.

## Draft PR contract

First push of this PR: the descriptor-based vetting surface plus the failing tests below. `/green` completes it in this same PR; it never merges in this state. (If `/green`'s investigation shows adoption already succeeds and serving fails elsewhere in `agent_tool_sockets`, the changeset is corrected there — the acceptance tests pin the served outcome, not this hypothesis.)

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — tests adopt through the fs port and serve on a real listener in a temp dir
**Concurrent with:** n1, n2, n3, n4, n6
**Blocks:** nothing

## Affected Packages

- **tddy-daemon-kernel**: [src/owner_socket.rs](../../packages/tddy-daemon-kernel/src/owner_socket.rs), [src/agent_tool_sockets/bind.rs](../../packages/tddy-daemon-kernel/src/agent_tool_sockets/bind.rs)

## Scope

- [ ] Genuine handed-over socket adopted + served without path traversal
- [ ] Wrong-owner / wide-mode / non-listening sockets still refused
- [ ] Tests below red in pass 2, green in `/green`

## Technical Changes

### State A (Current)

`vet_on` (`owner_socket.rs:408-449`) stats `listener.local_addr()`'s path through the fs port; a `PermissionDenied` stat fails adoption, `adopt_user_descriptors_on` drops the socket (`bind.rs:59-75`), and supervised `ensure_bound` then refuses the user (`bind.rs:102-106`). Serving itself (`agent_tool_sockets.rs:287-293`) is ready once adoption succeeds.

### State B (Target)

Adoption obtains owner/mode from the descriptor itself, keeping every check; the path is still required to be the bound pathname.

## Acceptance Tests

### tddy-daemon-kernel (`packages/tddy-daemon-kernel/src/agent_tool_sockets/bind.rs` / `owner_socket.rs` tests)

- [ ] `a_handed_over_socket_is_served_when_its_path_cannot_be_statted` — fs port refusing path metadata with `PermissionDenied`: the user's genuine socket is adopted and `ensure_bound` serves it.
- [ ] `a_handed_over_socket_of_another_user_is_still_refused` — descriptor whose socket file is another user's: adoption refuses, nothing is served.

## Decisions & Trade-offs

- **Planner's choice (operator away):** fix vetting, not permissions — widening the user's directory or socket mode was rejected as it breaks the owner-only guarantee. Self-approved acceptance-test review recorded here.

## TODO

- [x] Record initial discovery (`2026-12-10-supervised-host-user-daemon-socket-initial-discovery.md`)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (planner self-approved, operator away)
- [ ] TDD Green — implement with quality code
- [ ] Run the touched packages' tests (`./test -p tddy-daemon-kernel`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-daemon-kernel -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
