# flat-t4 SP1: coding-agent-specs and coding-subagent behind the agent-backend and discovery apis (#flat-t4 18)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- `tddy-coding-agent-specs` stops naming ~40 `tddy-agent-backend` implementation items: the stream-adapter port family and protocol values join `tddy-agent-backend/api`, the hooks codec family becomes the library part `tddy-agent-backend/hooks`, `agent_env` joins the `spawn-env` part from #1539, and the headless renderer is taken as a port.
- `tddy-coding-subagent` takes `SessionMode`/`BackendModel` and the renderer surface from the same api, and names only `tddy-discovery/api` items (P89: repoint the `use` lines; `coding_agent_defs_in` moves to its only caller).

## Rows cut

P86 `tddy-coding-agent-specs` -> `tddy-agent-backend`, P87 `tddy-coding-subagent` -> `tddy-agent-backend`, P89 `tddy-coding-subagent` -> `tddy-discovery`.

## Boundaries

- Classes: `tddy-coding-agent-specs`, `tddy-coding-subagent`, `tddy-agent-backend`, `tddy-discovery` are deep modules; `tddy-agent-backend/hooks` is a library part. New edges: to `//packages/tddy-agent-backend/api`, the hooks part, `//packages/tddy-discovery/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: P88 (`tddy-coding-subagent` -> `tddy-coding-agent-specs`) — specs is still an implementation to its other caller; it is cut when specs' callers are repointed, not here.

- Size: `tddy-coding-agent-specs` 3,528 production lines; `tddy-coding-subagent` measured at implementation. Treatment: none.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 18 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/specs-backend-discovery`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1543 (merged) | `tddy-agent-backend/api` backend module, `SessionMode`/`BackendModel` values | extends that api with the renderer/adapter surface | reopen P6/P218/P399 |
| #1539 (merged) | `tddy-agent-backend/spawn-env` (`env_non_empty`) | `agent_env` joins it | create a second env helper |

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory the ~40 agent-backend items specs uses (per #1543's record: stream-adapter ports, headless renderer + protocol values, launch/conversation-id adapters, hooks codec, `agent_env`, registry name lists) in `packages/tddy-coding-agent-specs/src`.
2. Move the hooks codec to `packages/tddy-agent-backend/hooks` (library part, row in `crates.json`, re-exported by agent-backend); move `agent_env` into `spawn-env`; put renderer/adapter ports and values in `tddy-agent-backend/api`.
3. Change `SpecHeadlessRenderer::new` to take the port (signature change owned here); repoint specs and coding-subagent.
4. P89: swap coding-subagent's BUILD dep to `//packages/tddy-discovery/api:api`, repoint `tddy_discovery::{subagent,openai,harness_profile}` uses, move `coding_agent_defs_in` to `tddy-session-agents/src/coding_agent.rs` as `coding_agent_defs_from` (per #1543's recorded steps).
5. Move the four golden/driver suites (incl. `permission_frames_acceptance`) that need real implementations to `whole/wiring-tests` parts.
6. Delete the row files (pass 2). Guard, scoped builds, specs/subagent tests.

## Decisions

- P89's test-file `use`-line edit is allowed here: #1543 recorded the exact steps and the only blocker was node ownership, which this node now has.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [ ] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
