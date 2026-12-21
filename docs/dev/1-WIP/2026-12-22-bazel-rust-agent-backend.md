# Changeset: Bazel for the Rust crates — build agent-backend, coding-agent-specs and workflow-engine with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — three large crates (53 integration-test files), many tests drive agent binaries
**Snapshot mode:** full
**PR**: [#1301](https://github.com/uppin/tddy-coder/pull/1301) · **Branch**: `feature/bazel-rust/agent-backend` · **Title**: `build(bazel): build agent-backend, coding-agent-specs and workflow-engine with Bazel (#bazel-rust 10/11)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-agent-backend-initial-discovery.md`](./2026-12-22-bazel-rust-agent-backend-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- Code issues in this node's crates — **unrelated**: each is a code-shape finding; this node adds `BUILD.bazel` files with globbed sources and changes no Rust code except a Bazel-required path lookup. None is claimed by an open PR:
  - `tddy-agent-backend`: `packages/tddy-agent-backend/docs/code-issues/complexity-claude-process-ndjson-stream.md`, `packages/tddy-agent-backend/docs/code-issues/complexity-cursor-process-cursor-stream.md`, `packages/tddy-agent-backend/docs/code-issues/complexity-headless-driver-run-turn.md`, `packages/tddy-agent-backend/docs/code-issues/complexity-spec-headless-invoke.md`, `packages/tddy-agent-backend/docs/code-issues/complexity-spec-headless-turn-read-read-turn.md`, `packages/tddy-agent-backend/docs/code-issues/oversized-file-stub.md`
  - `tddy-workflow-engine`: `packages/tddy-workflow-engine/docs/code-issues/complexity-backend-invoke-task-run.md`

## Affected packages

- [`tddy-agent-backend`](../../../packages/tddy-agent-backend/) — new `packages/tddy-agent-backend/BUILD.bazel`
- [`tddy-coding-agent-specs`](../../../packages/tddy-coding-agent-specs/) — new `packages/tddy-coding-agent-specs/BUILD.bazel`
- [`tddy-workflow-engine`](../../../packages/tddy-workflow-engine/) — new `packages/tddy-workflow-engine/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-agent-backend.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-agent-backend.md)
- Guide (delivered by n1): `docs/dev/guides/bazel.md`
- Background: [`docs/dev/todo/2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md)

## Summary and background

Adds Bazel targets for agent-backend, coding-agent-specs and workflow-engine.

The streak `#bazel-rust` adds Bazel as a second build of the Rust workspace, beside nix + cargo, for this
host only: no CI job, nothing in the cargo build changes, and Bazel needs no nix. It goes up the real
dependency graph (`cargo metadata`) wave by wave, one Cargo package to one Bazel build target plus its
test targets, and leaves protobuf codegen beyond `tddy-rpc`, LiveKit/webrtc, Tauri, VMs, sandboxes and
tests needing external binaries, containers or a nix shell for later, each recorded as a TODO.

## Responsibility

- `packages/tddy-agent-backend/BUILD.bazel`
- `packages/tddy-coding-agent-specs/BUILD.bazel`
- `packages/tddy-workflow-engine/BUILD.bazel`
- the `MODULE.bazel` manifest lines of `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-workflow-engine` (from `//:packages/<crate>/Cargo.toml` to `//packages/<crate>:Cargo.toml`), and any `crate.annotation` a third-party crate of these crates needs
- `bazel/acceptance/agent-backend.txt` — this node's acceptance list
- one TODO per crate with excluded tests: `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md`
- `.agents/skills/migration-to-bazel/SKILL.md` (created by #1292) — **add this PR's lessons learned**: anything that was not fluent — surprises, workarounds, dead ends, wrong premises in this plan (operator requirement, 2026-12-22). Edit only to add or correct lessons; another node's lesson is corrected, never deleted, unless this PR proves it wrong

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel`.
- No change to `bazel/rust.bzl` or `scripts/bazel-acceptance.sh` beyond what this node's crates strictly need — a macro change is raised with the bootstrap node's owner first and lands as its own commit, keeping existing callers working.
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`), and only when cargo, nix and CI stay green with it (orchestrator rule 1).
- No CI job, no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`.
- No test that runs git, a workspace binary, a sandbox, docker or a nix tool — those are listed as `excluded` with a TODO.

## Placement

**Streak:** `#bazel-rust` — n10 of 11
**Unit:** stack `bootstrap` — position 10 of 11 (n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · **n10** · n11)
**Base:** `feature/bazel-rust/rpc-transports` (n9)
**Snapshot mode:** full — the worktree builds Rust normally (the paths are Bazel and docs files plus Rust packages; `ci-web-only.ts` classifies them `full`)
**Why stacked:** its Bazel targets need targets from n1, n3, n5, n7, n8, n9, so those nodes sit below it

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` #1292 bootstrap (`feature/bazel-rust/bootstrap`) | macro, runner | every `BUILD.bazel` here calls `tddy_rust_crate`; the acceptance list runs through `scripts/bazel-acceptance.sh`; crate lines are edited in `MODULE.bazel`; depends on `tddy-fs` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n3` #1294 domain-libs (`feature/bazel-rust/domain-libs`) | workspace libraries | depends on `tddy-graph`, `tddy-usage`, `tddy-workflow` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n5` #1296 runtime-libs (`feature/bazel-rust/runtime-libs`) | workspace libraries | depends on `tddy-actions` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n7` #1298 restructure-git (`feature/bazel-rust/restructure-git`) | workspace libraries | depends on `tddy-session-store` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n8` #1299 session-libs (`feature/bazel-rust/session-libs`) | workspace libraries | depends on `tddy-changeset` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n9` #1300 rpc-transports (`feature/bazel-rust/rpc-transports`) | `//packages/tddy-toolcall`, `//packages/tddy-stdio` | depends on `tddy-toolcall` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/agent-backend.txt`, the acceptance list below;
- the TODO file of every crate whose tests the list marks `excluded`.

It fails because the listed packages have no `BUILD.bazel`: every label is unknown to `bazel query`. `/green` then adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 8 of 9
**Greenable independently:** once n1, n3, n5, n7, n8, n9 are green: `bazel build` of this node's targets needs theirs to build (a behaviour need, not only a surface)
**Concurrent with:** none
**Blocks:** n11

The streak's dependency edges (all behaviour needs):

    n2 ⇐ n1
    n3 ⇐ n1
    n4 ⇐ n1, n2
    n5 ⇐ n1, n2, n3, n4
    n6 ⇐ n1, n2, n4
    n7 ⇐ n1, n3, n4, n5
    n8 ⇐ n1, n3, n4, n5, n7
    n9 ⇐ n1, n3, n6, n8
    n10 ⇐ n1, n3, n5, n7, n8, n9
    n11 ⇐ n1, n3, n4, n5, n6, n7, n8, n9, n10
    (every edge is a behaviour need: a Bazel target cannot build until the targets it depends on build)

Stack line n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10 · n11 — waves 1 2 2 3 4 4 5 6 7 8 9 (never steps back). Order inside wave 2: n2 before n3 (n2 has 8 transitive dependents, n3 has 6); inside wave 4: n5 before n6 (5 vs 3).

## Scope

- [ ] Bazel targets for `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-workflow-engine` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/agent-backend.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier node regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green


## Technical changes

### State A

After n9: Bazel builds and tests the crates of n1–n9 (their acceptance lists pass under `scripts/bazel-acceptance.sh --all`). This node's crates have no `BUILD.bazel`; their `MODULE.bazel` manifest lines still read `//:packages/<crate>/Cargo.toml`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/agent-backend.txt` passes (and `--all` still passes): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO. cargo, nix, `./test` and CI unchanged and green.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps |
|---|---|---|---|---|---|
| [`tddy-agent-backend`](../../../packages/tddy-agent-backend/) | lib | 126 | 22 | — | `tddy-fs`, `tddy-session-store`, `tddy-toolcall`, `tddy-usage`, `tddy-workflow` |
| [`tddy-coding-agent-specs`](../../../packages/tddy-coding-agent-specs/) | lib | 94 | 31 | — | `tddy-actions`, `tddy-agent-backend`, `tddy-fs`, `tddy-usage`, `tddy-workflow` |
| [`tddy-workflow-engine`](../../../packages/tddy-workflow-engine/) | lib | 32 | 7 | — | `tddy-agent-backend`, `tddy-changeset`, `tddy-fs`, `tddy-graph`, `tddy-session-store`, `tddy-toolcall`, `tddy-workflow` |


## Implementation milestones

- [ ] `BUILD.bazel` per crate; `MODULE.bazel` manifest lines switched for these crates
- [ ] `bazel build` of every listed label green
- [ ] `bazel test` of every listed test label green; anything that needs an external binary moved to `excluded` + TODO
- [ ] `scripts/bazel-acceptance.sh --all` green; CI green on the PR
- [ ] Record lessons in the migration-to-bazel skill (`.agents/skills/migration-to-bazel/SKILL.md`)

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. Nothing new is written in
Rust: the acceptance is that the crates' **existing** tests run, unchanged, under Bazel.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build
and the existing tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier node's list; CI's cargo run proves the Bazel files broke
nothing in the cargo build. 

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/agent-backend.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

`bazel/acceptance/agent-backend.txt`:

```
# build(bazel): build agent-backend, coding-agent-specs and workflow-engine with Bazel (#bazel-rust 10/11)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/agent-backend.txt
build //packages/tddy-agent-backend:tddy-agent-backend
test  //packages/tddy-agent-backend:tddy-agent-backend-unit
test  //packages/tddy-agent-backend:test-agent_env_allow_list
test  //packages/tddy-agent-backend:test-codex_route_acceptance
test  //packages/tddy-agent-backend:test-conversation_id_adapter_unit
test  //packages/tddy-agent-backend:test-fs_port
test  //packages/tddy-agent-backend:test-headless_driver_acceptance
test  //packages/tddy-agent-backend:test-headless_renderer_port
test  //packages/tddy-agent-backend:test-opencode_route_acceptance
test  //packages/tddy-agent-backend:test-provider_route_acceptance
test  //packages/tddy-agent-backend:test-provider_route_file
test  //packages/tddy-agent-backend:test-remote_env_acceptance
test  //packages/tddy-agent-backend:test-route_by_spec_unit
test  //packages/tddy-agent-backend:test-spec_backend_integration
test  //packages/tddy-agent-backend:test-spec_backend_unit
test  //packages/tddy-agent-backend:test-split_session_env_acceptance
test  //packages/tddy-agent-backend:test-token_accounting_red
test  //packages/tddy-agent-backend:test-usage_tap_acceptance
build //packages/tddy-coding-agent-specs:tddy-coding-agent-specs
test  //packages/tddy-coding-agent-specs:tddy-coding-agent-specs-unit
test  //packages/tddy-coding-agent-specs:test-acp_slots_unit
test  //packages/tddy-coding-agent-specs:test-agent_env_base_load
test  //packages/tddy-coding-agent-specs:test-agent_registry_unit
test  //packages/tddy-coding-agent-specs:test-antigravity_managed_overlay_acceptance
test  //packages/tddy-coding-agent-specs:test-antigravity_orchestrator_settings_acceptance
test  //packages/tddy-coding-agent-specs:test-antigravity_spec_acceptance
test  //packages/tddy-coding-agent-specs:test-cli_spec_features_unit
test  //packages/tddy-coding-agent-specs:test-conversation_rotation_unit
test  //packages/tddy-coding-agent-specs:test-cursor_spec_acceptance
test  //packages/tddy-coding-agent-specs:test-fs_port
test  //packages/tddy-coding-agent-specs:test-harness_specs_acceptance
test  //packages/tddy-coding-agent-specs:test-headless_others_render_golden
test  //packages/tddy-coding-agent-specs:test-headless_protocol_spec_unit
test  //packages/tddy-coding-agent-specs:test-headless_render_golden
test  //packages/tddy-coding-agent-specs:test-host_agent_variant
test  //packages/tddy-coding-agent-specs:test-pass_env_schema
test  //packages/tddy-coding-agent-specs:test-remote_hooks_render_acceptance
test  //packages/tddy-coding-agent-specs:test-route_body_drift_acceptance
test  //packages/tddy-coding-agent-specs:test-route_inline_config_load
test  //packages/tddy-coding-agent-specs:test-routed_agent_unit
test  //packages/tddy-coding-agent-specs:test-spec_activity_acceptance
test  //packages/tddy-coding-agent-specs:test-spec_context_globs_acceptance
test  //packages/tddy-coding-agent-specs:test-spec_conversation_rotation_acceptance
test  //packages/tddy-coding-agent-specs:test-spec_effort
test  //packages/tddy-coding-agent-specs:test-spec_home_dirs_acceptance
test  //packages/tddy-coding-agent-specs:test-spec_load_acceptance
test  //packages/tddy-coding-agent-specs:test-spec_model_report
test  //packages/tddy-coding-agent-specs:test-spec_peer_name_acceptance
test  //packages/tddy-coding-agent-specs:test-spec_turn_input_acceptance
test  //packages/tddy-coding-agent-specs:test-spec_turn_input_delivery_acceptance
test  //packages/tddy-coding-agent-specs:test-usage_section_acceptance
build //packages/tddy-workflow-engine:tddy-workflow-engine
test  //packages/tddy-workflow-engine:test-fs_port
test  //packages/tddy-workflow-engine:test-remote_ctx_wiring_acceptance
test  //packages/tddy-workflow-engine:test-stack_progress_contract_acceptance
test  //packages/tddy-workflow-engine:test-workflow_reexport_shim
excluded packages/tddy-agent-backend/tests/acp_driver_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md
excluded packages/tddy-agent-backend/tests/acp_driver_stream_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md
excluded packages/tddy-agent-backend/tests/claude_acp_on_driver_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md
excluded packages/tddy-agent-backend/tests/headless_protocol_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md
excluded packages/tddy-agent-backend/tests/session_pointer.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md
excluded packages/tddy-agent-backend/tests/spec_headless_turn_deadline.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md
excluded packages/tddy-workflow-engine/src docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md
excluded packages/tddy-workflow-engine/tests/branch_worktree_intent_red.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md
excluded packages/tddy-workflow-engine/tests/changeset_demo_workflow_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md
excluded packages/tddy-workflow-engine/tests/post_workflow_pr_elicitation_merge_red.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md
```

**Red (pass 2, commit 2):** `scripts/bazel-acceptance.sh bazel/acceptance/agent-backend.txt` → exit 1, `ERROR: Bazel 'build' must be invoked from within a workspace` — the bootstrap node (#1292) is at its contract stage, so there is no `MODULE.bazel` yet; once it is green, every label fails as unknown until this node's `BUILD.bazel` files exist. The first contract push carried a malformed line (`excluded packages/tddy-workflow-engine/src (unit tests) …`, rejected by the runner's list check before Bazel ran); a follow-up commit names the in-crate tests by their directory, `packages/tddy-workflow-engine/src`, and the list validation now passes: every `excluded` test is named by its TODO.

**Acceptance review (6e):** self-approved by the planner on the orchestrator's delegation (operator AFK, 2026-12-22), against its rules: every label is one of this node's crates' library / binary / in-crate test / `tests/*.rs` targets; every left-out test is `excluded` with a TODO naming it and the reason; nothing outside the minimal Bazel layer. **Unit/integration red:** none to write — the crates' existing tests are the acceptance, run by the `test` labels.

### Excluded tests

| Test | Why it is left out (detected) | TODO |
|---|---|---|
| `packages/tddy-agent-backend/tests/acp_driver_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |
| `packages/tddy-agent-backend/tests/acp_driver_stream_acceptance.rs` | spawns a child process; runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |
| `packages/tddy-agent-backend/tests/claude_acp_on_driver_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |
| `packages/tddy-agent-backend/tests/headless_protocol_unit.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |
| `packages/tddy-agent-backend/tests/session_pointer.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |
| `packages/tddy-agent-backend/tests/spec_headless_turn_deadline.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-agent-backend.md` |
| `packages/tddy-workflow-engine/src` (in-crate tests) | uses excluded dev-dependency tddy-testing-commons | `docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md` |
| `packages/tddy-workflow-engine/tests/branch_worktree_intent_red.rs` | uses excluded crate tddy-testing-commons | `docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md` |
| `packages/tddy-workflow-engine/tests/changeset_demo_workflow_acceptance.rs` | uses excluded crate tddy-testing-commons | `docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md` |
| `packages/tddy-workflow-engine/tests/post_workflow_pr_elicitation_merge_red.rs` | uses excluded crate tddy-testing-commons | `docs/dev/todo/2026-12-22-bazel-tests-tddy-workflow-engine.md` |

## Decisions & trade-offs

- **Operator decisions (planning interview, 2026-12-22):** tests in scope are unit tests and integration tests that run on hexagonal ports / in-memory adapters (loopback inside the test process allowed), **including** the `fs_port.rs`-style guards that scan the crate's own `src/` (package files as test data); sandbox/process libraries build, their spawning tests are excluded with a TODO; disk cache capped at 10 GB; protoc via an 8th node (`#bazel-rust 6/11`); lib+bin packages map to `rust_library` + `rust_binary`; a crate whose third-party native build needs more than a crate_universe annotation is **excluded with a TODO and reported**, pre-approved.
- **Orchestrator direction (operator AFK, 2026-12-22):** keep the migration minimal — only a Bazel layer (`MODULE.bazel`, `BUILD.bazel`, `.bazelrc`, `.bzl`, scripts); restructure code only where Bazel really needs it, keeping cargo + nix + CI green; deps nix provides come through Bazel (rules_rust toolchain, BCR `toolchains_protoc`); at every fork take the recommended option and record it here; 6e self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is this node's "failing test": `build`/`test` labels that must pass, `excluded` test files with the TODO that records them. `scripts/bazel-acceptance.sh <list>` is the check; `scripts/bazel-acceptance.sh --all` re-checks every earlier node.
- **Exclusion detection is a heuristic** (grep for process spawning, workspace binaries, docker, git, sandboxes, excluded dev-dependencies). The implementer may move a listed test to `excluded` when it turns out to need any of those, writing it into the crate's TODO — never the other way without running it.

## Technical debt & production readiness

_Populated during development._

## Refactoring needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO

- [x] Record initial discovery (`2026-12-22-bazel-rust-agent-backend-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Record lessons in the migration-to-bazel skill (`.agents/skills/migration-to-bazel/SKILL.md`)
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
