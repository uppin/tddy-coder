# flat-t4 LK2: daemon-livekit and screenshare behind tddy-livekit/api values and ports (#flat-t4 21)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-livekit` and `tddy-screenshare` stop naming the `tddy-livekit` implementation for token generation, room connection and participant values. The values move to (or are re-exported by) the existing `tddy-livekit/api`; token minting and the room connector become ports the daemon wiring injects.

## Rows cut

P117 `tddy-daemon-livekit` -> `tddy-livekit`, P240 `tddy-screenshare` -> `tddy-livekit`.

## Boundaries

- Classes: `tddy-daemon-livekit`, `tddy-screenshare`, `tddy-livekit` are deep modules; `tddy-daemon` is wiring. New edges: -> `//packages/tddy-livekit/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: T33 (`tddy-session-lifecycle` test-only -> `tddy-livekit`). Token minting itself does not move into the api (per #1546's correction, the api holds values/constants; minting is a port).

- Size: `tddy-daemon-livekit` 5,564 production lines. Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 21 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/livekit-callers`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1546 LK1 (merged) | `tddy-livekit/api` (three constants), catalog api | extends the api with the values/ports these callers need | cut P53/T5/T26 again |

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory `tddy_livekit::` uses in `tddy-daemon-livekit` (`TokenGenerator`, `LiveKitParticipant`, `LiveKitRpcClientFactory`/`RpcClient`, `room_connector::LiveKitRoomConnector`, `tddy_room_options`, `chunking`, gathering policies) and in `tddy-screenshare`.
2. Put values in `tddy-livekit/api`; define the token/room ports there with the exact call-site signatures.
3. Repoint both callers; swap BUILD deps to the api.
4. Inject the real generator/connector in `tddy-daemon` wiring.
5. Suites needing a real room move to `whole/wiring-tests`; unit tests use doubles.
6. Delete the row files (pass 2). Guard, scoped builds, both crates' tests.

## Decisions

- P117 was deferred from LK1 to this node by #1546's orchestrator check; the scope here follows that record.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
