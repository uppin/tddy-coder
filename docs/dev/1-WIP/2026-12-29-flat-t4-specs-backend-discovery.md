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
- **Operator's decision, 2026-12-30:** `permission_frames_acceptance.rs` moves to `whole/wiring-tests` with `mod support;` and `support::start`; assertions unchanged. This widens the 2026-12-29 one-line permission for P89.
- `FieldEq` and `FieldPath` moved to a new `tddy-usage/api`: the agent-backend api names them (the usage tap of `HeadlessCommand` and `OpenSession`), and an interface may not depend on the `tddy-usage` implementation. `tddy-usage` re-exports them at their old paths.
- The headless start helper of the subagent wiring tests is its own support module (`tests/headless_support`), so each suite compiles only the helper it calls.

## Executor status

Implemented by hand (no `tddy-tools restructure`) on 2026-12-29, rebased onto `origin/master` at `5e772ef71` (#1580; #1581/#1572 behind it) with no conflicts. Dependency verdict: standalone as the PR body claims — `## Dependencies` names only #1543 and #1539, both merged; #1582 (node 17) is not a dependency and nothing here invents a divergent API for it.

Per `## Plan`:

1. Inventoried the agent-backend items of `tddy-coding-agent-specs/src` and `tddy-coding-subagent/src`: stream-adapter/headless-renderer ports and protocol values, launch/conversation-id/ACP-hooks adapter traits, the ACP conversation values and `ConversationDriver` port, the provider-route support values, the hooks codec, `agent_env`, and the registry name lists.
2. Hooks codec moved to the new library part `packages/tddy-agent-backend/hooks` (crate `tddy-agent-backend-hooks`, row in `crates.json`, re-exported by `tddy-agent-backend` at its old paths); `agent_env` moved into `packages/tddy-agent-backend/spawn-env` (re-exported at its old path); the adapter/renderer ports, ACP values and route support values are in `packages/tddy-agent-backend/api` (`api/adapters.rs`, `api/acp.rs`, extended `api/provider_route.rs`), re-exported by the implementation at its old paths.
3. `SpecHeadlessRenderer::new` now takes the ports (`Arc<dyn StreamAdapterRegistry>`, `Arc<dyn LaunchAdapterRegistry>`); specs validates adapter names against the api name lists, and coding-subagent takes an opened `Arc<dyn ConversationDriver>` via `CodingAgentSession::with_conversation`/`over` — the driver is spawned and opened by the wiring caller (`tddy-session-agents`, through the implementation's `open_acp_conversation`). All `SpecHeadlessRenderer::new` callers (spec wiring tests, `tddy-coder`, `tddy-session-lifecycle`) pass the builtin registries as ports.
4. P89: coding-subagent's BUILD dep is `//packages/tddy-discovery/api:api`, its `tddy_discovery::{subagent,openai,harness_profile}` uses are repointed to `tddy_discovery_api::api::…`, and `coding_agent_defs_in` moved to `tddy-session-agents/src/coding_agent.rs` as `coding_agent_defs_from` (the profiles-directory read stays with the discovery implementation, which that wiring crate already depends on).
5. Suites needing real implementations moved to `whole/wiring-tests` parts: the four specs suites (`headless_render_golden`, `headless_others_render_golden`, `headless_protocol_spec_unit`, `route_body_drift_acceptance`) and nine coding-subagent driver suites (incl. `permission_frames_acceptance`), the latter starting sessions through a shared `tests/support` wiring helper. Both wiring crates are registered in `crates.json`, the root `Cargo.toml`, `Cargo.lock` and `//:workspace-cargo-files`.
6. Row files already deleted (pass 2). Checks run locally without compilation: rustfmt `--check` on every changed `.rs`, `git diff --check`, `cargo-lock.ts`, `workspace-cargo-files.test.ts` (5 pass), duplicate-label scan (no duplicates in touched BUILDs), and Bazel analysis-only `build --nobuild` over the touched trees (292 targets, success). The flat-dependencies guard test needs Bazel's generated `RULES` and was not run as a script; CI's `guard_test` is the authority. No local test/compilation run, per the node's constraints — rustc type errors, if any remain, surface on CI.

Fix on `7fec0ee22` (CI Compile run 52610285419, sole error E0277 at `packages/tddy-session-agents/src/coding_agent.rs:215`): option (a) — the plan intends `HeadlessDriver` to be usable as an `Arc<dyn ConversationDriver>` (Executor status item 3 above: coding-subagent takes an opened `Arc<dyn ConversationDriver>`, headless via `CodingAgentSession::over` over a `HeadlessDriver`; `packages/tddy-agent-backend/docs/architecture.md` likewise states `ConversationDriver` is implemented by `HeadlessDriver` and by `AcpConversation`). The api move dropped `HeadlessDriver`'s impl while keeping `AcpConversation`'s, so it is restored in `packages/tddy-agent-backend/src/backend/headless_driver.rs` delegating to the existing `begin_turn`/`TurnSlot`/`run_turn` and the running turn's `Notify` (`agent_pid` keeps the trait default `None`, as the trait doc specifies for headless). No public trait shape changed and no behaviour changed. Sweep: the only other cast to `Arc<dyn ConversationDriver>` from `HeadlessDriver` is `packages/tddy-coding-subagent/whole/wiring-tests/tests/support/mod.rs:44`, fixed by the same impl; every other `HeadlessDriver` consumer calls `prompt_turn`/`cancel_turn` through the trait and is likewise restored.

## TODO

- [x] Record initial discovery (companion file)
- [x] Create changeset (this file)
- [x] Pass 2: delete the row files in `## Rows cut` (stacked contract commit)
- [x] `/green`: implement per `## Plan` (see `## Executor status`; guard and scoped tests are CI's to run — no local compilation per the node constraints)
- [ ] `/validate-changes`, then `/pr-wrap` (wrap docs, correct the title, ready the PR)
