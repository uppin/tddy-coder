# Changeset: Bazel for the Rust crates — build task, metrics, sandbox and the other process crates with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — six crates, two bin-only packages, sandbox/process libraries whose spawning tests are excluded
**Snapshot mode:** full
**PR**: [#1295](https://github.com/uppin/tddy-coder/pull/1295) · **Branch**: `feature/bazel-rust/process-libs` · **Title**: `build(bazel): build task, metrics, sandbox and the other process crates with Bazel (#bazel-rust 4/11)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-process-libs-initial-discovery.md`](./2026-12-22-bazel-rust-process-libs-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- Code issues in this node's crates — **unrelated**: each is a code-shape finding; this node adds `BUILD.bazel` files with globbed sources and changes no Rust code except a Bazel-required path lookup. None is claimed by an open PR:
  - `tddy-task`: `packages/tddy-task/docs/code-issues/complexity-terminal-capture-feed.md`, `packages/tddy-task/docs/code-issues/oversized-file-terminal-capture.md`
  - `tddy-sandbox`: `packages/tddy-sandbox/docs/code-issues/oversized-file-builder.md`

## Affected packages

- [`tddy-task`](../../../packages/tddy-task/) — new `packages/tddy-task/BUILD.bazel`
- [`tddy-metrics`](../../../packages/tddy-metrics/) — new `packages/tddy-metrics/BUILD.bazel`
- [`tddy-sandbox`](../../../packages/tddy-sandbox/) — new `packages/tddy-sandbox/BUILD.bazel`
- [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/) — new `packages/tddy-subagent-worktree/BUILD.bazel`
- [`tddy-acp-stub`](../../../packages/tddy-acp-stub/) — new `packages/tddy-acp-stub/BUILD.bazel`
- [`tddy-git-clone`](../../../packages/tddy-git-clone/) — new `packages/tddy-git-clone/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-process-libs.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-process-libs.md)
- Guide (delivered by n1): `docs/dev/guides/bazel.md`
- Background: [`docs/dev/todo/2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md)

## Summary and background

Adds Bazel targets for the six wave-2 crates that run or describe processes: task, metrics, sandbox, subagent-worktree, acp-stub (bin), git-clone (bin). Libraries build; tests that spawn git, a child process or a sandbox are left out with a TODO (operator decision).

The streak `#bazel-rust` adds Bazel as a second build of the Rust workspace, beside nix + cargo, for this
host only: no CI job, nothing in the cargo build changes, and Bazel needs no nix. It goes up the real
dependency graph (`cargo metadata`) wave by wave, one Cargo package to one Bazel build target plus its
test targets, and leaves protobuf codegen beyond `tddy-rpc`, LiveKit/webrtc, Tauri, VMs, sandboxes and
tests needing external binaries, containers or a nix shell for later, each recorded as a TODO.

## Responsibility

- `packages/tddy-task/BUILD.bazel`
- `packages/tddy-metrics/BUILD.bazel`
- `packages/tddy-sandbox/BUILD.bazel`
- `packages/tddy-subagent-worktree/BUILD.bazel`
- `packages/tddy-acp-stub/BUILD.bazel`
- `packages/tddy-git-clone/BUILD.bazel`
- the `MODULE.bazel` manifest lines of `tddy-task`, `tddy-metrics`, `tddy-sandbox`, `tddy-subagent-worktree`, `tddy-acp-stub`, `tddy-git-clone` (from `//:packages/<crate>/Cargo.toml` to `//packages/<crate>:Cargo.toml`), and any `crate.annotation` a third-party crate of these crates needs
- `bazel/acceptance/process-libs.txt` — this node's acceptance list
- one TODO per crate with excluded tests: `docs/dev/todo/2026-12-22-bazel-tests-tddy-git-clone.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-metrics.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-task.md`
- `.agents/skills/migration-to-bazel/SKILL.md` (created by #1292) — **add this PR's lessons learned**: anything that was not fluent — surprises, workarounds, dead ends, wrong premises in this plan (operator requirement, 2026-12-22). Edit only to add or correct lessons; another node's lesson is corrected, never deleted, unless this PR proves it wrong

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel`.
- No change to `bazel/rust.bzl` or `scripts/bazel-acceptance.sh` beyond what this node's crates strictly need — a macro change is raised with the bootstrap node's owner first and lands as its own commit, keeping existing callers working.
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`), and only when cargo, nix and CI stay green with it (orchestrator rule 1).
- No CI job, no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`.
- No test that runs git, a workspace binary, a sandbox, docker or a nix tool — those are listed as `excluded` with a TODO.

## Placement

**Streak:** `#bazel-rust` — n4 of 11
**Unit:** stack `bootstrap` — position 4 of 11 (n1 · n2 · n3 · **n4** · n5 · n6 · n7 · n8 · n9 · n10 · n11)
**Base:** `feature/bazel-rust/domain-libs` (n3)
**Snapshot mode:** full — the worktree builds Rust normally (the paths are Bazel and docs files plus Rust packages; `ci-web-only.ts` classifies them `full`)
**Why stacked:** its Bazel targets need targets from n1, n2, so those nodes sit below it

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` #1292 bootstrap (`feature/bazel-rust/bootstrap`) | `tddy_rust_crate`, the runner, `//packages/tddy-fs` | every `BUILD.bazel` here calls `tddy_rust_crate`; the acceptance list runs through `scripts/bazel-acceptance.sh`; crate lines are edited in `MODULE.bazel`; depends on `tddy-fs` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n2` #1293 leaf-crates (`feature/bazel-rust/leaf-crates`) | `//packages/tddy-limits` | depends on `tddy-limits` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/process-libs.txt`, the acceptance list below;
- the TODO file of every crate whose tests the list marks `excluded`.

It fails because the listed packages have no `BUILD.bazel`: every label is unknown to `bazel query`. `/green` then adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 3 of 9
**Greenable independently:** once n1, n2 are green: `bazel build` of this node's targets needs theirs to build (a behaviour need, not only a surface)
**Concurrent with:** none
**Blocks:** n5, n6, n7, n8, n9, n10, n11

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

- [ ] Bazel targets for `tddy-task`, `tddy-metrics`, `tddy-sandbox`, `tddy-subagent-worktree`, `tddy-acp-stub`, `tddy-git-clone` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/process-libs.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier node regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green


## Technical changes

### State A

After n3: Bazel builds and tests the crates of n1–n3 (their acceptance lists pass under `scripts/bazel-acceptance.sh --all`). This node's crates have no `BUILD.bazel`; their `MODULE.bazel` manifest lines still read `//:packages/<crate>/Cargo.toml`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/process-libs.txt` passes (and `--all` still passes): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO. cargo, nix, `./test` and CI unchanged and green.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps |
|---|---|---|---|---|---|
| [`tddy-task`](../../../packages/tddy-task/) | lib | 29 | 16 | — | `tddy-fs` |
| [`tddy-metrics`](../../../packages/tddy-metrics/) | lib | 0 | 5 | — | `tddy-limits` |
| [`tddy-sandbox`](../../../packages/tddy-sandbox/) | lib | 37 | 8 | — | `tddy-fs` |
| [`tddy-subagent-worktree`](../../../packages/tddy-subagent-worktree/) | lib | 21 | 8 | — | `tddy-fs` |
| [`tddy-acp-stub`](../../../packages/tddy-acp-stub/) | bin: tddy-acp-stub | 0 | 1 | — | `tddy-fs` |
| [`tddy-git-clone`](../../../packages/tddy-git-clone/) | bin: tddy-git-clone | 0 | 2 | — | `tddy-fs` |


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

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/process-libs.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

`bazel/acceptance/process-libs.txt`:

```
# build(bazel): build task, metrics, sandbox and the other process crates with Bazel (#bazel-rust 4/11)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/process-libs.txt
build //packages/tddy-task:tddy-task
test  //packages/tddy-task:tddy-task-unit
test  //packages/tddy-task:test-capture_recording_unit
test  //packages/tddy-task:test-fs_port
test  //packages/tddy-task:test-kept_tasks_acceptance
test  //packages/tddy-task:test-pty_channel
test  //packages/tddy-task:test-task_log_acceptance
test  //packages/tddy-task:test-task_log_tags
test  //packages/tddy-task:test-terminal_capture_offsets
test  //packages/tddy-task:test-terminal_capture_replay
test  //packages/tddy-task:test-terminal_capture_replay_from
test  //packages/tddy-task:test-terminal_capture_sequence_point
test  //packages/tddy-task:test-terminal_capture_snapshot
test  //packages/tddy-task:test-terminal_capture_text_grid
test  //packages/tddy-task:test-terminal_capture_window
test  //packages/tddy-task:test-terminal_crop
test  //packages/tddy-task:test-terminal_styles
build //packages/tddy-metrics:tddy-metrics
test  //packages/tddy-metrics:test-connection_families
test  //packages/tddy-metrics:test-endpoint
test  //packages/tddy-metrics:test-process_footprint
test  //packages/tddy-metrics:test-process_stats
build //packages/tddy-sandbox:tddy-sandbox
test  //packages/tddy-sandbox:tddy-sandbox-unit
test  //packages/tddy-sandbox:test-context_dir_sync_acceptance
test  //packages/tddy-sandbox:test-context_glob_match_unit
test  //packages/tddy-sandbox:test-context_manifest_unit
test  //packages/tddy-sandbox:test-context_preamble_unit
test  //packages/tddy-sandbox:test-fs_port
test  //packages/tddy-sandbox:test-no_agent_vocabulary
test  //packages/tddy-sandbox:test-unsupported_on_non_darwin
build //packages/tddy-subagent-worktree:tddy-subagent-worktree
test  //packages/tddy-subagent-worktree:tddy-subagent-worktree-unit
test  //packages/tddy-subagent-worktree:test-fs_port
build //packages/tddy-acp-stub:tddy-acp-stub
test  //packages/tddy-acp-stub:test-fs_port
build //packages/tddy-git-clone:tddy-git-clone
test  //packages/tddy-git-clone:test-fs_port
excluded packages/tddy-task/tests/cancellation.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-task.md
excluded packages/tddy-metrics/tests/process_tree.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-metrics.md
excluded packages/tddy-sandbox/tests/context_manifest_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox.md
excluded packages/tddy-subagent-worktree/tests/caller_sync_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md
excluded packages/tddy-subagent-worktree/tests/conversation_worktree_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md
excluded packages/tddy-subagent-worktree/tests/diff_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md
excluded packages/tddy-subagent-worktree/tests/range_pull_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md
excluded packages/tddy-subagent-worktree/tests/reset_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md
excluded packages/tddy-subagent-worktree/tests/run_in_conversation_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md
excluded packages/tddy-subagent-worktree/tests/subagent_lineage_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md
excluded packages/tddy-git-clone/tests/clone_helper.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-git-clone.md
```

**Red (pass 2, commit 2):** `scripts/bazel-acceptance.sh bazel/acceptance/process-libs.txt` → exit 2, `ERROR: Bazel 'build' must be invoked from within a workspace` — the bootstrap node (#1292) is at its contract stage, so there is no `MODULE.bazel` yet; once it is green, every label fails as unknown until this node's `BUILD.bazel` files exist. The list validation passes: every `excluded` test is named by its TODO.

**Acceptance review (6e):** self-approved by the planner on the orchestrator's delegation (operator AFK, 2026-12-22), against its rules: every label is one of this node's crates' library / binary / in-crate test / `tests/*.rs` targets; every left-out test is `excluded` with a TODO naming it and the reason; nothing outside the minimal Bazel layer. **Unit/integration red:** none to write — the crates' existing tests are the acceptance, run by the `test` labels.

### Excluded tests

| Test | Why it is left out (detected) | TODO |
|---|---|---|
| `packages/tddy-task/tests/cancellation.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-task.md` |
| `packages/tddy-metrics/tests/process_tree.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-metrics.md` |
| `packages/tddy-sandbox/tests/context_manifest_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-sandbox.md` |
| `packages/tddy-subagent-worktree/tests/caller_sync_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |
| `packages/tddy-subagent-worktree/tests/conversation_worktree_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |
| `packages/tddy-subagent-worktree/tests/diff_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |
| `packages/tddy-subagent-worktree/tests/range_pull_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |
| `packages/tddy-subagent-worktree/tests/reset_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |
| `packages/tddy-subagent-worktree/tests/run_in_conversation_acceptance.rs` | spawns a child process; runs git; uses excluded crate tddy-tool-engine | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |
| `packages/tddy-subagent-worktree/tests/subagent_lineage_acceptance.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-subagent-worktree.md` |
| `packages/tddy-git-clone/tests/clone_helper.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git-clone.md` |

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-process-libs-initial-discovery.md`)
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
