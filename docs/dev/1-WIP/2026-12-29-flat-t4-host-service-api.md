# flat-t4 HS1: a host-service api for its remaining callers (#flat-t4 24)

**Type**: Refactor
**Complexity**: 4/5
**Snapshot mode:** full

## Responsibility

- New `packages/tddy-host-service/api`: host vocabulary (registry sightings, `DaemonInstanceId`/eligible-daemon values, desktop targets, lifecycle values) plus ports for the registry, prompts, peer routing and lifecycle operations. `HostServiceImpl` implements the ports; wiring injects it.
- Every remaining caller repoints to the api (`HostServiceImpl` is named today by daemon-rpc and session-lifecycle; they take the port instead).

## Rows cut

P19 `tddy-agent-launch` -> `tddy-host-service`, P116 `tddy-daemon-livekit` -> `tddy-host-service`, P138 `tddy-daemon-rpc` -> `tddy-host-service`, P183 `tddy-host-roster` -> `tddy-host-service`, P237 `tddy-screen-sharing` -> `tddy-host-service`, P264 `tddy-session-agents` -> `tddy-host-service`, P274 `tddy-session-files` -> `tddy-host-service`, P295 `tddy-session-lifecycle` -> `tddy-host-service`, P326 `tddy-session-split` -> `tddy-host-service`, P355 `tddy-telegram-control` -> `tddy-host-service`, P388 `tddy-vm` -> `tddy-host-service`.

## Boundaries

- Classes: `tddy-host-service` and all callers are deep modules; injectors are wiring. New edges: callers -> `//packages/tddy-host-service/api` only.
- This change **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.
- Out of scope: P193 (`tddy-host-service` -> `tddy-spawn`, the reverse direction) and host-service's own size split.

- Size: `tddy-host-service` 11,604 production lines (over the limit before this change; this change adds only the api and re-exports — the split of host-service itself is separate planned work). Treatment: none, stated per rule 10.

## Prerequisites

- [2026-12-25 — flat-dependencies split order](../todo/2026-12-25-flat-dependencies-split-order.md) — considered: targets over 10,000 lines state treatment `none` in `## Boundaries`; their splits are separate planned work, not absorbed here. No entry is claimed or deleted by this node.


## Placement

**Streak:** `#flat-t4` — node 24 of the tranche planned 2026-12-29 (nodes 15-25)
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/host-service-api`
**Snapshot mode:** full — the implementer worktree builds Rust normally
**Why standalone:** depends on no node of this tranche, and no node of this tranche depends on it (placement rule 2). Sequencing facts on already-open PRs outside the tranche are in `## Dependencies`; they order `/green`, they do not stack this branch.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1540 (merged) | `Tasks` port held by host-service's `HostLifecycle` | the lifecycle port here composes with it | change the task port |
| #1548 (merged) | terminal/PTY/remote-shell apis | host prompts/keys stay host-service's own surface | reopen terminal rows |

## Draft PR contract

Pass 1 (this document, commit 1) publishes the plan. Pass 2 (commit 2, stacked on this branch) deletes the allowlist row files named in `## Rows cut`, so `//tools/flat-dependencies:guard_test` fails on exactly those edges until `/green` cuts them. The contract an executor compiles against is the guard failure plus the signatures named in `## Plan` — no stub code is published, and this PR must never merge before `/green` implements it. Labelled `ready-for-impl` when both commits are pushed.

## Green wave

**Wave:** 1 of 1 in this tranche
**Greenable independently:** yes — every test mounts this node's own crates or injects a double for the new port; no test needs another tranche node's behaviour
**Concurrent with:** every other node of nodes 15-25 (each touches a different target api; shared manifest lines are neighbouring-line conflicts resolved by whoever lands second)
**Blocks:** nothing in this tranche

## Plan

1. Inventory per caller (discovery companion): registry (`HostRegistry`, `HostSighting`, `now_unix_ms`), multi-host values (`DaemonInstanceId`, `EligibleDaemonInfo`, `EligibleDaemonSource`, `LocalOnlyEligibleDaemonSource`), prompts (`HostPromptRegistry`, `PendingPrompt`), peer routing (`PeerRouting`), lifecycle (`HostPower`, capabilities/state, task-kind constants), desktop targets/keypair, `ssh_agent::AgentSocketResolver`, `test_util::encrypt_for_host` (test-only: move to a test support part, not the api).
2. Sort values vs ports (registry/prompts/routing/lifecycle are ports; ids, sightings, constants are values).
3. Create the api; `HostServiceImpl` implements the ports; re-export from `lib.rs`.
4. Repoint callers group by group; swap BUILD deps; inject from wiring.
5. Suites needing the real service move to `whole/wiring-tests` parts.
6. Delete the row files (pass 2). Guard, scoped builds, host-service + caller tests.

## Decisions

- `test_util` helpers do not enter the api: test support belongs in a `library_for_tests` part, per the classes table.

- Draft PRs for this tranche are labelled `ready-for-impl` so an executor session can pick a node up with `/green` (which rebases onto its base and checks `## Dependencies` first).
- One borderline call, recorded for the orchestrator to overrule: the tranche stays standalone-per-node (the pattern nodes 1-14 landed with) rather than registering a `gh stack`, because no node consumes another tranche node's surface.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [ ] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [ ] `/green`: implement per `## Plan`, guard green, scoped builds + tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
