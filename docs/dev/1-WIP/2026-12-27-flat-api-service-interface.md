# Changeset: refactor(service): move the generated protocol into tddy-service-interface

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 5 — about 950 caller files renamed by script, a new interface crate with a build script, a codegen path change
**Snapshot mode:** full
**PR**: _(pass 2)_ · **Branch**: `feature/flat-api/service-interface` · **Title**: `refactor(service): move the generated protocol into tddy-service-interface (#flat-api 1/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-service-interface-initial-discovery.md).

## Affected Packages

- `packages/tddy-service` — deep_module
- `packages/tddy-accounts` — deep_module
- `packages/tddy-agent-launch` — deep_module
- `packages/tddy-app-debug` — deep_module
- `packages/tddy-bsp` — deep_module
- `packages/tddy-cli-sessions` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-daemon-sandbox` — deep_module
- `packages/tddy-demo-vm-service` — deep_module
- `packages/tddy-discovery` — deep_module
- `packages/tddy-github` — deep_module
- `packages/tddy-host-roster` — deep_module
- `packages/tddy-host-service` — deep_module
- `packages/tddy-index-daemon` — deep_module
- `packages/tddy-livekit` — deep_module
- `packages/tddy-model-registry` — deep_module
- `packages/tddy-projects` — deep_module
- `packages/tddy-remote-git-repo` — deep_module
- `packages/tddy-sandbox-darwin` — deep_module
- `packages/tddy-sandbox-runner` — deep_module
- `packages/tddy-screen-sharing` — deep_module
- `packages/tddy-screenshare` — deep_module
- `packages/tddy-session-files` — deep_module
- `packages/tddy-session-split` — deep_module
- `packages/tddy-session-sync` — deep_module
- `packages/tddy-session-tool-client` — deep_module
- `packages/tddy-telegram` — deep_module
- `packages/tddy-telegram-control` — deep_module
- `packages/tddy-terminal-rpc` — deep_module
- `packages/tddy-tool-engine` — deep_module
- `packages/tddy-tools` — deep_module
- `packages/tddy-vm` — deep_module
- `packages/tddy-work-queue` — deep_module
- `packages/tddy-worktree-service` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-service-interface.txt` — this node's acceptance list

## Summary

Gives the protocol of `tddy-service` a crate of its own, `tddy-service-interface`, built by the same build script and protoc step, and moves every caller that needs only the protocol onto it. `tddy-service` depends on the interface and re-exports it, so wiring nodes need no change. `tddy-codegen` emits `tddy_service_interface::{to_tonic_status, to_rpc_status}` in generated adapters. Cuts 33 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-27 (master with #1385): 540 rows (487 `P`, 53 `T`). This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- [`2026-09-10-tddy-livekit-depends-on-tddy-service-for-two-call-sites.md`](../todo/2026-09-10-tddy-livekit-depends-on-tddy-service-for-two-call-sites.md) — ✅ RESOLVED HERE: `tddy-livekit` depends on the interface crate only
- [`2026-09-10-tddy-service-depends-on-tddy-tui-so-every-service-crate-builds-the-tui.md`](../todo/2026-09-10-tddy-service-depends-on-tddy-tui-so-every-service-crate-builds-the-tui.md) — ⚠ DURING: the cut crates stop building the TUI; `tddy-service`'s own rows P242/P243 stay
- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines change only `use` paths; treatment `none`

## Responsibility

- `packages/tddy-service-interface` — **new crate**, class `interface` (row in `crates.json`): the generated protobuf / connect-rpc / tonic code, `SERVICE_DESCRIPTOR_BYTES`, `tonic_status` (`to_tonic_status`, `to_rpc_status`), the redacted `Debug` impls of the generated types, `service_coordinates`, the `session_activity` / `session_agents` / `worktree_activity` / `participant_identity` constants, `TokenProvider`, `SessionTokenAuthenticator`, `json_to_proto_value`, the pure `convert_acp` and `acp_replay` frame functions, `conversation_transcript_dir` and the `CONVERSATION_ROW_*` constants, `CodexOAuthDetected::from_authorize_url`, the `ServerMessage` constructor for a session-document approval
- Deleting the rows P2, P25, P43, P52, P63, P109, P162, P167, P173, P179, P185, P192, P200, P212, P221, P223, P226, P232, P238, P241, P275, P330, P336, P339, P351, P356, P362, P369, P378, P389, P395, P408, P204 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P2` | `tddy-accounts` (deep_module) | `tddy-service` | 2,362 / 3,839 |
| `P25` | `tddy-agent-launch` (deep_module) | `tddy-service` | 35,830 / 20,897 |
| `P43` | `tddy-app-debug` (deep_module) | `tddy-service` | 2,334 / 1,524 |
| `P52` | `tddy-bsp` (deep_module) | `tddy-service` | 738 / 489 |
| `P63` | `tddy-cli-sessions` (deep_module) | `tddy-service` | 4,909 / 3,345 |
| `P109` | `tddy-daemon-kernel` (deep_module) | `tddy-service` | 5,628 / 4,029 |
| `P162` | `tddy-daemon-sandbox` (deep_module) | `tddy-service` | 4,789 / 4,303 |
| `P167` | `tddy-demo-vm-service` (deep_module) | `tddy-service` | 269 / 0 |
| `P173` | `tddy-discovery` (deep_module) | `tddy-service` | 6,242 / 9,053 |
| `P179` | `tddy-github` (deep_module) | `tddy-service` | 3,577 / 3,293 |
| `P185` | `tddy-host-roster` (deep_module) | `tddy-service` | 2,716 / 2,441 |
| `P192` | `tddy-host-service` (deep_module) | `tddy-service` | 11,591 / 8,350 |
| `P200` | `tddy-index-daemon` (deep_module) | `tddy-service` | 5,019 / 7,067 |
| `P212` | `tddy-model-registry` (deep_module) | `tddy-service` | 2,475 / 3,456 |
| `P221` | `tddy-projects` (deep_module) | `tddy-service` | 901 / 2,266 |
| `P223` | `tddy-remote-git-repo` (deep_module) | `tddy-service` | 664 / 455 |
| `P226` | `tddy-sandbox-darwin` (deep_module) | `tddy-service` | 408 / 1,190 |
| `P232` | `tddy-sandbox-runner` (deep_module) | `tddy-service` | 2,822 / 1,953 |
| `P238` | `tddy-screen-sharing` (deep_module) | `tddy-service` | 2,895 / 2,408 |
| `P241` | `tddy-screenshare` (deep_module) | `tddy-service` | 546 / 145 |
| `P275` | `tddy-session-files` (deep_module) | `tddy-service` | 4,490 / 2,655 |
| `P330` | `tddy-session-split` (deep_module) | `tddy-service` | 4,139 / 2,402 |
| `P336` | `tddy-session-sync` (deep_module) | `tddy-service` | 1,547 / 1,231 |
| `P339` | `tddy-session-tool-client` (deep_module) | `tddy-service` | 1,842 / 1,511 |
| `P351` | `tddy-telegram` (deep_module) | `tddy-service` | 972 / 575 |
| `P356` | `tddy-telegram-control` (deep_module) | `tddy-service` | 5,970 / 7,606 |
| `P362` | `tddy-terminal-rpc` (deep_module) | `tddy-service` | 2,555 / 3,344 |
| `P369` | `tddy-tool-engine` (deep_module) | `tddy-service` | 11,842 / 10,696 |
| `P378` | `tddy-tools` (deep_module) | `tddy-service` | 6,819 / 7,986 |
| `P389` | `tddy-vm` (deep_module) | `tddy-service` | 5,564 / 5,035 |
| `P395` | `tddy-work-queue` (deep_module) | `tddy-service` | 5,452 / 5,153 |
| `P408` | `tddy-worktree-service` (deep_module) | `tddy-service` | 6,081 / 7,994 |
| `P204` | `tddy-livekit` (deep_module) | `tddy-service` | 2,215 / 960 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n1 of 9
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it. It shares only `allowlist.json`, `guard_test.py` `MAY_STAY`, `crates.json` and `Cargo.lock` lines with other nodes; whichever merges second rebases.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

None: this node depends on no other node of the streak.

## Draft PR contract

The first push of this PR (commit 2): the rows P2, P25, P43, P52, P63, P109, P162, P167, P173, P179, P185, P192, P200, P212, P221, P223, P226, P232, P238, P241, P275, P330, P336, P339, P351, P356, P362, P369, P378, P389, P395, P408, P204 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-service-interface.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Blocks:** nothing

The streak's real dependency edges (`⇐` behaviour need):

```
n1 service-interface:   —   (standalone)
n2 task-values:         —   (standalone)
n3 credentials-values:  —
n4 session-store-api:   —
n5 actions-api:         —   (standalone)
n6 remote-shell-api:    ⇐ n3   (CoderCredentials holds SecretString)
n7 github-api:          ⇐ n4   (its traits return WorkflowError)
n8 ssh-key-api:         ⇐ n6   (KeyRefusal holds ShellAddress), n3
n9 fs-entry-points:     —   (standalone)
```

Units: stack `credentials-values` — n3 · n6 · n8 (waves 1 2 3); stack `session-store-api` — n4 · n7 (waves 1 2); standalone n1, n2, n5, n9.
Streak order: wave 1 n1, n2 (the orchestrator's biggest-cut-first readying order), n3 (2 transitive dependents), n4 (1), n5, n9 (0) · wave 2 n6, n7 · wave 3 n8. n9 is labelled last (see `## Decisions`).

## Scope

- [ ] The new targets of § Responsibility, each with its `crates.json` row when it is a crate or part, and a README first paragraph naming its class (rule 6)
- [ ] Each caller of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, paths rewritten
- [ ] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

33 deep modules depend on `tddy-service` for its generated types, its descriptor, constants and pure helpers; the generated adapters of `tddy-index-daemon` and `tddy-terminal-rpc` call `tddy_service::to_tonic_status`. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- New crate `packages/tddy-service-interface` (`Cargo.toml`, `BUILD.bazel` with `build_script = True, protoc = True`, `build.rs` and `build/` moved from `tddy-service`, reading the `.proto` files where they are through an exported filegroup); the root module layout (`proto`, `gen`, `tonic_*`) is kept so the build scripts' `crate::…` paths hold.
- `tddy-service` depends on it and `pub use`s it; its service implementations, transcript I/O and the conversions that need `tddy-changeset` / `tddy-agent-backend` / `tddy-presenter` stay.
- `tddy-codegen/src/generator.rs` `TONIC_STATUS_PATH` names the interface crate; `tddy-index-daemon` and `tddy-terminal-rpc` build scripts follow.
- Callers: `tddy_service::` → `tddy_service_interface::` **by a scripted rename** (a reviewed script, never hand edits), BUILD `deps` and Cargo deps switched per crate.
- `tddy-livekit/examples/echo_server.rs` uses `EchoServiceImpl`: it moves to a wiring package or is deleted with its reference (decided in pass 2, recorded).

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-service-interface.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **An interface crate, not an `:api` target**: `tddy_rust_api` has no build script, protoc or OUT_DIR; the guide allows `tddy-<module>-interface` as the other form.
- **Generated servers in an interface**: the tonic / connect server traits carry dispatch code that the generator writes; they are the port the implementations fill, so they belong with the messages. Recorded as a decision because the guide says an interface holds no logic.
- **Scripted rename** of `tddy_service::` paths (orchestrator: mechanical, not by hand), committed with the script's command in the commit message.
- **Kept rows**: P80 (`tddy-coder` builds the services; its composition moves to a wiring crate later), P104, P118, P143, P253, P267, P302 (need a `TranscriptStore` / `AgentActivityWire` / token-service port and moved tests) — tranche 3.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [ ] Create failing acceptance tests (rows deleted; guard red)
- [ ] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [ ] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
