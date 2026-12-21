# Changeset: Bazel for the Rust crates — build tddy-core, presenter, tui, ssh-key and sandbox-recipes with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — five crates incl. tddy-core and tddy-tui
**Snapshot mode:** full
**PR**: [#1302](https://github.com/uppin/tddy-coder/pull/1302) · **Branch**: `feature/bazel-rust/core-crates` · **Title**: `build(bazel): build tddy-core, presenter, tui, ssh-key and sandbox-recipes with Bazel (#bazel-rust 11/11)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-core-crates-initial-discovery.md`](./2026-12-22-bazel-rust-core-crates-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- Code issues in this node's crates — **unrelated**: each is a code-shape finding; this node adds `BUILD.bazel` files with globbed sources and changes no Rust code except a Bazel-required path lookup. None is claimed by an open PR:
  - `tddy-presenter`: `packages/tddy-presenter/docs/code-issues/complexity-presenter-impl-activity-capture-agent-activity.md`, `packages/tddy-presenter/docs/code-issues/complexity-presenter-impl-poll-workflow.md`, `packages/tddy-presenter/docs/code-issues/complexity-presenter-impl-questions-send-clarification-answers.md`, `packages/tddy-presenter/docs/code-issues/complexity-presenter-impl-view-channels-handle-intent.md`, `packages/tddy-presenter/docs/code-issues/complexity-presenter-impl-workflow-run-try-handle-start-slash-line.md`, `packages/tddy-presenter/docs/code-issues/complexity-workflow-runner-handle-elicitation.md`, `packages/tddy-presenter/docs/code-issues/complexity-workflow-runner-run-start-goal-without-output-dir.md`, `packages/tddy-presenter/docs/code-issues/complexity-workflow-runner-run-workflow.md`, `packages/tddy-presenter/docs/code-issues/oversized-file-workflow-runner.md`
  - `tddy-tui`: `packages/tddy-tui/docs/code-issues/complexity-event-loop-run-event-loop.md`, `packages/tddy-tui/docs/code-issues/complexity-feature-input-buffer-backspace.md`, `packages/tddy-tui/docs/code-issues/complexity-feature-input-buffer-insert-char.md`, `packages/tddy-tui/docs/code-issues/complexity-feature-input-buffer-move-left.md`, `packages/tddy-tui/docs/code-issues/complexity-feature-input-buffer-move-right.md`, `packages/tddy-tui/docs/code-issues/complexity-mouse-map-click-dynamic-area.md`, `packages/tddy-tui/docs/code-issues/complexity-mouse-map-handle-mouse-event.md`, `packages/tddy-tui/docs/code-issues/complexity-render-draw.md`, `packages/tddy-tui/docs/code-issues/complexity-render-editing-prompt-cursor-position.md`, `packages/tddy-tui/docs/code-issues/complexity-render-render-question.md`, `packages/tddy-tui/docs/code-issues/complexity-view-state-handle-feature-slash-menu-key.md`, `packages/tddy-tui/docs/code-issues/complexity-view-state-handle-multiselect-key-view-local.md`, `packages/tddy-tui/docs/code-issues/complexity-view-state-handle-running-key-view-local.md`, `packages/tddy-tui/docs/code-issues/complexity-view-state-handle-select-key-view-local.md`, `packages/tddy-tui/docs/code-issues/complexity-virtual-tui-process-virtual-tui-input-chunk.md`, `packages/tddy-tui/docs/code-issues/oversized-file-virtual-tui.md`

## Affected packages

- [`tddy-presenter`](../../../packages/tddy-presenter/) — new `packages/tddy-presenter/BUILD.bazel`
- [`tddy-core`](../../../packages/tddy-core/) — new `packages/tddy-core/BUILD.bazel`
- [`tddy-sandbox-recipes`](../../../packages/tddy-sandbox-recipes/) — new `packages/tddy-sandbox-recipes/BUILD.bazel`
- [`tddy-ssh-key`](../../../packages/tddy-ssh-key/) — new `packages/tddy-ssh-key/BUILD.bazel`
- [`tddy-tui`](../../../packages/tddy-tui/) — new `packages/tddy-tui/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-core-crates.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-core-crates.md)
- Guide (delivered by n1): `docs/dev/guides/bazel.md`
- Background: [`docs/dev/todo/2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md)

## Summary and background

Adds Bazel targets for presenter, core, sandbox-recipes, ssh-key and tui — the last crates tddy-rpc unblocks without LiveKit, Tauri or a VM.

The streak `#bazel-rust` adds Bazel as a second build of the Rust workspace, beside nix + cargo, for this
host only: no CI job, nothing in the cargo build changes, and Bazel needs no nix. It goes up the real
dependency graph (`cargo metadata`) wave by wave, one Cargo package to one Bazel build target plus its
test targets, and leaves protobuf codegen beyond `tddy-rpc`, LiveKit/webrtc, Tauri, VMs, sandboxes and
tests needing external binaries, containers or a nix shell for later, each recorded as a TODO.

## Responsibility

- `packages/tddy-presenter/BUILD.bazel`
- `packages/tddy-core/BUILD.bazel`
- `packages/tddy-sandbox-recipes/BUILD.bazel`
- `packages/tddy-ssh-key/BUILD.bazel`
- `packages/tddy-tui/BUILD.bazel`
- the `MODULE.bazel` manifest lines of `tddy-presenter`, `tddy-core`, `tddy-sandbox-recipes`, `tddy-ssh-key`, `tddy-tui` (from `//:packages/<crate>/Cargo.toml` to `//packages/<crate>:Cargo.toml`), and any `crate.annotation` a third-party crate of these crates needs
- `bazel/acceptance/core-crates.txt` — this node's acceptance list
- one TODO per crate with excluded tests: `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-recipes.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-tui.md`
- `.agents/skills/migration-to-bazel/SKILL.md` (created by #1292) — **add this PR's lessons learned**: anything that was not fluent — surprises, workarounds, dead ends, wrong premises in this plan (operator requirement, 2026-12-22). Edit only to add or correct lessons; another node's lesson is corrected, never deleted, unless this PR proves it wrong

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel`.
- No change to `bazel/rust.bzl` or `scripts/bazel-acceptance.sh` beyond what this node's crates strictly need — a macro change is raised with the bootstrap node's owner first and lands as its own commit, keeping existing callers working.
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`), and only when cargo, nix and CI stay green with it (orchestrator rule 1).
- No CI job, no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`.
- No test that runs git, a workspace binary, a sandbox, docker or a nix tool — those are listed as `excluded` with a TODO.

## Placement

**Streak:** `#bazel-rust` — n11 of 11
**Unit:** stack `bootstrap` — position 11 of 11 (n1 · n2 · n3 · n4 · n5 · n6 · n7 · n8 · n9 · n10 · **n11**)
**Base:** `feature/bazel-rust/agent-backend` (n10)
**Snapshot mode:** full — the worktree builds Rust normally (the paths are Bazel and docs files plus Rust packages; `ci-web-only.ts` classifies them `full`)
**Why stacked:** its Bazel targets need targets from n1, n3, n4, n5, n6, n7, n8, n9, n10, so those nodes sit below it

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` #1292 bootstrap (`feature/bazel-rust/bootstrap`) | macro, runner | every `BUILD.bazel` here calls `tddy_rust_crate`; the acceptance list runs through `scripts/bazel-acceptance.sh`; crate lines are edited in `MODULE.bazel`; depends on `tddy-fs`; dev-depends on `tddy-fs` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n3` #1294 domain-libs (`feature/bazel-rust/domain-libs`) | workspace libraries | depends on `tddy-agent-skills`, `tddy-log`, `tddy-workflow`; dev-depends on `tddy-graph` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n4` #1295 process-libs (`feature/bazel-rust/process-libs`) | workspace libraries | depends on `tddy-sandbox` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n5` #1296 runtime-libs (`feature/bazel-rust/runtime-libs`) | workspace libraries | depends on `tddy-actions`, `tddy-remote-shell` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n6` #1297 rpc-protoc (`feature/bazel-rust/rpc-protoc`) | `//packages/tddy-rpc` (ssh-key) | depends on `tddy-rpc` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n7` #1298 restructure-git (`feature/bazel-rust/restructure-git`) | workspace libraries | depends on `tddy-git`, `tddy-session-store` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n8` #1299 session-libs (`feature/bazel-rust/session-libs`) | workspace libraries | depends on `tddy-changeset`, `tddy-session-actions`, `tddy-session-worktree` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n9` #1300 rpc-transports (`feature/bazel-rust/rpc-transports`) | `//packages/tddy-toolcall` | depends on `tddy-toolcall` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n10` #1301 agent-backend (`feature/bazel-rust/agent-backend`) | `//packages/tddy-agent-backend`, `//packages/tddy-workflow-engine` | depends on `tddy-agent-backend`, `tddy-workflow-engine` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/core-crates.txt`, the acceptance list below;
- the TODO file of every crate whose tests the list marks `excluded`.

It fails because the listed packages have no `BUILD.bazel`: every label is unknown to `bazel query`. `/green` then adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 9 of 9
**Greenable independently:** once n1, n3, n4, n5, n6, n7, n8, n9, n10 are green: `bazel build` of this node's targets needs theirs to build (a behaviour need, not only a surface)
**Concurrent with:** none
**Blocks:** nothing in the streak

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

- [ ] Bazel targets for `tddy-presenter`, `tddy-core`, `tddy-sandbox-recipes`, `tddy-ssh-key`, `tddy-tui` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/core-crates.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier node regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green


## Technical changes

### State A

After n10: Bazel builds and tests the crates of n1–n10 (their acceptance lists pass under `scripts/bazel-acceptance.sh --all`). This node's crates have no `BUILD.bazel`; their `MODULE.bazel` manifest lines still read `//:packages/<crate>/Cargo.toml`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/core-crates.txt` passes (and `--all` still passes): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO. cargo, nix, `./test` and CI unchanged and green.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps |
|---|---|---|---|---|---|
| [`tddy-presenter`](../../../packages/tddy-presenter/) | lib | 59 | 3 | — | `tddy-agent-backend`, `tddy-agent-skills`, `tddy-changeset`, `tddy-fs`, `tddy-log`, `tddy-session-store`, `tddy-session-worktree`, `tddy-toolcall`, `tddy-workflow`, `tddy-workflow-engine` |
| [`tddy-core`](../../../packages/tddy-core/) | lib | 1 | 4 | — | `tddy-agent-backend`, `tddy-agent-skills`, `tddy-changeset`, `tddy-git`, `tddy-log`, `tddy-presenter`, `tddy-session-actions`, `tddy-session-store`, `tddy-session-worktree`, `tddy-toolcall`, `tddy-workflow`, `tddy-workflow-engine` |
| [`tddy-sandbox-recipes`](../../../packages/tddy-sandbox-recipes/) | lib | 1 | 8 | — | `tddy-actions`, `tddy-core`, `tddy-fs`, `tddy-sandbox` |
| [`tddy-ssh-key`](../../../packages/tddy-ssh-key/) | lib | 0 | 1 | — | `tddy-core`, `tddy-remote-shell`, `tddy-rpc` |
| [`tddy-tui`](../../../packages/tddy-tui/) | lib | 125 | 6 | — | `tddy-core` |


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

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/core-crates.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

`bazel/acceptance/core-crates.txt`:

```
# build(bazel): build tddy-core, presenter, tui, ssh-key and sandbox-recipes with Bazel (#bazel-rust 11/11)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/core-crates.txt
build //packages/tddy-presenter:tddy-presenter
test  //packages/tddy-presenter:tddy-presenter-unit
test  //packages/tddy-presenter:test-fs_port
test  //packages/tddy-presenter:test-post_workflow_pr_elicitation_acceptance
test  //packages/tddy-presenter:test-presenter_split_shape
build //packages/tddy-core:tddy-core
test  //packages/tddy-core:tddy-core-unit
test  //packages/tddy-core:test-core_facade_paths
test  //packages/tddy-core:test-core_facade_shape
test  //packages/tddy-core:test-core_foundations_shape
test  //packages/tddy-core:test-session_store_shape
build //packages/tddy-sandbox-recipes:tddy-sandbox-recipes
test  //packages/tddy-sandbox-recipes:tddy-sandbox-recipes-unit
test  //packages/tddy-sandbox-recipes:test-fs_port
test  //packages/tddy-sandbox-recipes:test-lower_jail_sections_unit
test  //packages/tddy-sandbox-recipes:test-lower_mirror_over_a_seeded_home_unit
test  //packages/tddy-sandbox-recipes:test-persistent_home_unit
test  //packages/tddy-sandbox-recipes:test-route_files
test  //packages/tddy-sandbox-recipes:test-route_secrets
test  //packages/tddy-sandbox-recipes:test-tool_grants_unit
build //packages/tddy-ssh-key:tddy-ssh-key
test  //packages/tddy-ssh-key:test-settle_key
build //packages/tddy-tui:tddy-tui
test  //packages/tddy-tui:tddy-tui-unit
test  //packages/tddy-tui:test-chain_phase2_acceptance
test  //packages/tddy-tui:test-chain_phase2_unit
test  //packages/tddy-tui:test-error_recovery_apply_event
test  //packages/tddy-tui:test-fs_port
test  //packages/tddy-tui:test-worktree_status_bar_sync_apply_event
excluded packages/tddy-sandbox-recipes/tests/lower_network_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-recipes.md
excluded packages/tddy-tui/tests/virtual_tui_ctrl_c_kills_child.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-tui.md
```

**Red (pass 2, commit 2):** `scripts/bazel-acceptance.sh bazel/acceptance/core-crates.txt` → exit 2, `ERROR: Bazel 'build' must be invoked from within a workspace` — the bootstrap node (#1292) is at its contract stage, so there is no `MODULE.bazel` yet; once it is green, every label fails as unknown until this node's `BUILD.bazel` files exist. The list validation passes: every `excluded` test is named by its TODO.

**Acceptance review (6e):** self-approved by the planner on the orchestrator's delegation (operator AFK, 2026-12-22), against its rules: every label is one of this node's crates' library / binary / in-crate test / `tests/*.rs` targets; every left-out test is `excluded` with a TODO naming it and the reason; nothing outside the minimal Bazel layer. **Unit/integration red:** none to write — the crates' existing tests are the acceptance, run by the `test` labels.

### Excluded tests

| Test | Why it is left out (detected) | TODO |
|---|---|---|
| `packages/tddy-sandbox-recipes/tests/lower_network_unit.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox-recipes.md` |
| `packages/tddy-tui/tests/virtual_tui_ctrl_c_kills_child.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-tui.md` |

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-core-crates-initial-discovery.md`)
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
