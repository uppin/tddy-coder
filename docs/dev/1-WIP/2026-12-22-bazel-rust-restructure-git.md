# Changeset: Bazel for the Rust crates — build code-restructuring, git, session-store and test-hosts with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 4 — code-restructuring alone has 99 integration-test files, most of which run git, rust-analyzer or workspace binaries; ring/aws-lc in session-store and test-hosts
**Snapshot mode:** full
**PR**: [#1298](https://github.com/uppin/tddy-coder/pull/1298) · **Branch**: `feature/bazel-rust/restructure-git` · **Title**: `build(bazel): build code-restructuring, git, session-store and test-hosts with Bazel (#bazel-rust 7/11)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-restructure-git-initial-discovery.md`](./2026-12-22-bazel-rust-restructure-git-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- Code issues in this node's crates — **unrelated**: each is a code-shape finding; this node adds `BUILD.bazel` files with globbed sources and changes no Rust code except a Bazel-required path lookup. None is claimed by an open PR:
  - `tddy-code-restructuring`: `packages/tddy-code-restructuring/docs/code-issues/complexity-readiness-silence-verdict.md`, `packages/tddy-code-restructuring/docs/code-issues/complexity-runner-preflight-moves.md`, `packages/tddy-code-restructuring/docs/code-issues/complexity-rust-facade-lines.md`, `packages/tddy-code-restructuring/docs/code-issues/duplication-compile-gate-baseline-packages-moves-files-across-crates.md`, `packages/tddy-code-restructuring/docs/code-issues/duplication-lib-written-by-run-op-id-suffix.md`, `packages/tddy-code-restructuring/docs/code-issues/oversized-file-backends-rust.md`, `packages/tddy-code-restructuring/docs/code-issues/oversized-file-crate-move-test-modules.md`, `packages/tddy-code-restructuring/docs/code-issues/oversized-file-runner-store-run.md`, `packages/tddy-code-restructuring/docs/code-issues/oversized-file-test-binary.md`, `packages/tddy-code-restructuring/docs/code-issues/oversized-file-verify-retarget.md`, `packages/tddy-code-restructuring/docs/code-issues/signature-spawn-record-process-start.md`
  - `tddy-git`: `packages/tddy-git/docs/code-issues/oversized-file-remote.md`

## Affected packages

- [`tddy-code-restructuring`](../../../packages/tddy-code-restructuring/) — new `packages/tddy-code-restructuring/BUILD.bazel`
- [`tddy-git`](../../../packages/tddy-git/) — new `packages/tddy-git/BUILD.bazel`
- [`tddy-session-store`](../../../packages/tddy-session-store/) — new `packages/tddy-session-store/BUILD.bazel`
- [`tddy-test-hosts`](../../../packages/tddy-test-hosts/) — new `packages/tddy-test-hosts/BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-restructure-git.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-restructure-git.md)
- Guide (delivered by n1): `docs/dev/guides/bazel.md`
- Background: [`docs/dev/todo/2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md)

## Summary and background

Adds Bazel targets for the wave-4 crates: code-restructuring (lib + bin), git, session-store, test-hosts.

The streak `#bazel-rust` adds Bazel as a second build of the Rust workspace, beside nix + cargo, for this
host only: no CI job, nothing in the cargo build changes, and Bazel needs no nix. It goes up the real
dependency graph (`cargo metadata`) wave by wave, one Cargo package to one Bazel build target plus its
test targets, and leaves protobuf codegen beyond `tddy-rpc`, LiveKit/webrtc, Tauri, VMs, sandboxes and
tests needing external binaries, containers or a nix shell for later, each recorded as a TODO.

## Responsibility

- `packages/tddy-code-restructuring/BUILD.bazel`
- `packages/tddy-git/BUILD.bazel`
- `packages/tddy-session-store/BUILD.bazel`
- `packages/tddy-test-hosts/BUILD.bazel`
- the `MODULE.bazel` manifest lines of `tddy-code-restructuring`, `tddy-git`, `tddy-session-store`, `tddy-test-hosts` (from `//:packages/<crate>/Cargo.toml` to `//packages/<crate>:Cargo.toml`), and any `crate.annotation` a third-party crate of these crates needs
- `bazel/acceptance/restructure-git.txt` — this node's acceptance list
- one TODO per crate with excluded tests: `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md`, `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md`
- `.agents/skills/migration-to-bazel/SKILL.md` (created by #1292) — **add this PR's lessons learned**: anything that was not fluent — surprises, workarounds, dead ends, wrong premises in this plan (operator requirement, 2026-12-22). Edit only to add or correct lessons; another node's lesson is corrected, never deleted, unless this PR proves it wrong

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel`.
- No change to `bazel/rust.bzl` or `scripts/bazel-acceptance.sh` beyond what this node's crates strictly need — a macro change is raised with the bootstrap node's owner first and lands as its own commit, keeping existing callers working.
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`), and only when cargo, nix and CI stay green with it (orchestrator rule 1).
- No CI job, no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`.
- No test that runs git, a workspace binary, a sandbox, docker or a nix tool — those are listed as `excluded` with a TODO.

## Placement

**Streak:** `#bazel-rust` — n7 of 11
**Unit:** stack `bootstrap` — position 7 of 11 (n1 · n2 · n3 · n4 · n5 · n6 · **n7** · n8 · n9 · n10 · n11)
**Base:** `feature/bazel-rust/rpc-protoc` (n6)
**Snapshot mode:** full — the worktree builds Rust normally (the paths are Bazel and docs files plus Rust packages; `ci-web-only.ts` classifies them `full`)
**Why stacked:** its Bazel targets need targets from n1, n3, n4, n5, so those nodes sit below it

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` #1292 bootstrap (`feature/bazel-rust/bootstrap`) | macro, runner, `//packages/tddy-fs` | every `BUILD.bazel` here calls `tddy_rust_crate`; the acceptance list runs through `scripts/bazel-acceptance.sh`; crate lines are edited in `MODULE.bazel`; depends on `tddy-fs` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n3` #1294 domain-libs (`feature/bazel-rust/domain-libs`) | `//packages/tddy-workflow` | depends on `tddy-workflow` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n4` #1295 process-libs (`feature/bazel-rust/process-libs`) | `//packages/tddy-task` | depends on `tddy-task` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |
| `n5` #1296 runtime-libs (`feature/bazel-rust/runtime-libs`) | `//packages/tddy-actions`, `//packages/tddy-lsp`, `//packages/tddy-remote-shell` | depends on `tddy-actions`, `tddy-lsp`, `tddy-remote-shell` | change its `BUILD.bazel` files, the macro's API or the runner — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/restructure-git.txt`, the acceptance list below;
- the TODO file of every crate whose tests the list marks `excluded`.

It fails because the listed packages have no `BUILD.bazel`: every label is unknown to `bazel query`. `/green` then adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 5 of 9
**Greenable independently:** once n1, n3, n4, n5 are green: `bazel build` of this node's targets needs theirs to build (a behaviour need, not only a surface)
**Concurrent with:** none
**Blocks:** n8, n9, n10, n11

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

- [ ] Bazel targets for `tddy-code-restructuring`, `tddy-git`, `tddy-session-store`, `tddy-test-hosts` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/restructure-git.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier node regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green


## Technical changes

### State A

After n6: Bazel builds and tests the crates of n1–n6 (their acceptance lists pass under `scripts/bazel-acceptance.sh --all`). This node's crates have no `BUILD.bazel`; their `MODULE.bazel` manifest lines still read `//:packages/<crate>/Cargo.toml`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/restructure-git.txt` passes (and `--all` still passes): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO. cargo, nix, `./test` and CI unchanged and green.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps |
|---|---|---|---|---|---|
| [`tddy-code-restructuring`](../../../packages/tddy-code-restructuring/) | lib · bin: fake_lsp | 1181 | 99 | — | `tddy-fs`, `tddy-lsp`, `tddy-task` |
| [`tddy-git`](../../../packages/tddy-git/) | lib | 22 | 7 | — | `tddy-fs`, `tddy-remote-shell` |
| [`tddy-session-store`](../../../packages/tddy-session-store/) | lib | 17 | 1 | — | `tddy-actions`, `tddy-fs`, `tddy-task`, `tddy-workflow` |
| [`tddy-test-hosts`](../../../packages/tddy-test-hosts/) | lib | 4 | 0 | — | `tddy-actions` |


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

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/restructure-git.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

`bazel/acceptance/restructure-git.txt`:

```
# build(bazel): build code-restructuring, git, session-store and test-hosts with Bazel (#bazel-rust 7/11)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/restructure-git.txt
build //packages/tddy-code-restructuring:tddy-code-restructuring
build //packages/tddy-code-restructuring:bin-fake_lsp
test  //packages/tddy-code-restructuring:tddy-code-restructuring-unit
test  //packages/tddy-code-restructuring:test-check_precondition_parity
test  //packages/tddy-code-restructuring:test-cluster_move
test  //packages/tddy-code-restructuring:test-crate_move_children
test  //packages/tddy-code-restructuring:test-crate_move_restricted_declarations
test  //packages/tddy-code-restructuring:test-detach_method
test  //packages/tddy-code-restructuring:test-engine_module_edges_shape
test  //packages/tddy-code-restructuring:test-fs_port
test  //packages/tddy-code-restructuring:test-function_length_budget
test  //packages/tddy-code-restructuring:test-grouped_use_crate_move
test  //packages/tddy-code-restructuring:test-move_impl_members_plan_lines
test  //packages/tddy-code-restructuring:test-move_to_crate_widening
test  //packages/tddy-code-restructuring:test-new_crate_acceptance
test  //packages/tddy-code-restructuring:test-one_renderer_for_every_front_end
test  //packages/tddy-code-restructuring:test-snapshot_rewrites_the_header
test  //packages/tddy-code-restructuring:test-snapshot_writes_a_missing_header
test  //packages/tddy-code-restructuring:test-test_binary_move
test  //packages/tddy-code-restructuring:test-verify_accounts_for_a_member_move
test  //packages/tddy-code-restructuring:test-verify_accounts_for_a_rebind
test  //packages/tddy-code-restructuring:test-verify_accounts_for_a_retarget
test  //packages/tddy-code-restructuring:test-verify_accounts_for_declared_repoints
test  //packages/tddy-code-restructuring:test-verify_accounts_for_facade_re_points
test  //packages/tddy-code-restructuring:test-verify_detach
build //packages/tddy-git:tddy-git
test  //packages/tddy-git:tddy-git-unit
test  //packages/tddy-git:test-batch_mode_ssh_command
test  //packages/tddy-git:test-fs_port
test  //packages/tddy-git:test-no_fixture_root_in_production
test  //packages/tddy-git:test-remote_checkout_acceptance
build //packages/tddy-session-store:tddy-session-store
test  //packages/tddy-session-store:tddy-session-store-unit
test  //packages/tddy-session-store:test-fs_port
build //packages/tddy-test-hosts:tddy-test-hosts
test  //packages/tddy-test-hosts:tddy-test-hosts-unit
excluded packages/tddy-code-restructuring/tests/anchors_command_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/anchors_package_relative_path.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/apply_code_action.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/apply_compile_gate_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/apply_preflight_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/apply_tidy_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/cancellation_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/cluster_move_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/crate_move_test_modules.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/detach_method_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/escaping_types_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/every_spawn_is_recorded.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/extract_facade_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/extract_method_clean_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/extract_method_control_flow_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/extract_method_guard_lift_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/extract_method_signature_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/extract_variable_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/extraction_defects_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/facade_cycle_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/impl_item_anchor_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/impl_seam_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/import_pass_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/index_health_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/inline_paths_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/item_anchor_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/language_support_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/library_returns_its_results.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/live_plans_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_facades_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_fidelity_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_impl_members_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_item_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_item_beyond_the_basics_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_item_creates_module_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_item_into_an_existing_module_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_item_of_an_item_the_destination_imports_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_item_outside_facade_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_item_path_attribute_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_item_paths_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_module_to_crate_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_paths_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/move_to_crate_widening_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/multi_seam_extract_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/nested_module_move_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/plan_store_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/plan_store_resume_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/prelude_shadow_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/read_fields_through_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/read_fields_through_plan_lines.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/relative_visibility_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/rename_cross_file_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/reparent_module_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/reparent_module_beyond_the_basics_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/reparent_module_through_the_old_parents_import_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/repoint_call_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/repoint_call_plan_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/repoint_facade_imports_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/repoint_facade_imports_live_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/retarget_impl_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/retarget_impl_delegator_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/retarget_impl_plan_lines.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/same_crate_deep_check_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/same_crate_widening_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/sibling_module_paths_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/signature_assists_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/signature_rewrites_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/silent_server_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/spawn_record_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/static_check_item_anchors.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/test_module_reference_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/transactional_groups_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/unlinked_file_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/verify_by_support.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/wait_heartbeat_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/wedged_request_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-code-restructuring/tests/workspace_root_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md
excluded packages/tddy-git/tests/as_user_worktree.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md
excluded packages/tddy-git/tests/bounded_remote_git.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md
excluded packages/tddy-git/tests/branch_worktree_resolution.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md
```

**Red (pass 2, commit 2):** `scripts/bazel-acceptance.sh bazel/acceptance/restructure-git.txt` → exit 2, `ERROR: Bazel 'build' must be invoked from within a workspace` — the bootstrap node (#1292) is at its contract stage, so there is no `MODULE.bazel` yet; once it is green, every label fails as unknown until this node's `BUILD.bazel` files exist. The list validation passes: every `excluded` test is named by its TODO.

**Acceptance review (6e):** self-approved by the planner on the orchestrator's delegation (operator AFK, 2026-12-22), against its rules: every label is one of this node's crates' library / binary / in-crate test / `tests/*.rs` targets; every left-out test is `excluded` with a TODO naming it and the reason; nothing outside the minimal Bazel layer. **Unit/integration red:** none to write — the crates' existing tests are the acceptance, run by the `test` labels.

### Excluded tests

| Test | Why it is left out (detected) | TODO |
|---|---|---|
| `packages/tddy-code-restructuring/tests/anchors_command_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/anchors_package_relative_path.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/apply_code_action.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/apply_compile_gate_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/apply_preflight_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/apply_tidy_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/cancellation_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/cluster_move_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/crate_move_test_modules.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/detach_method_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/escaping_types_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/every_spawn_is_recorded.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_facade_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_method_clean_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_method_control_flow_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_method_guard_lift_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_method_signature_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extract_variable_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/extraction_defects_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/facade_cycle_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/impl_item_anchor_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/impl_seam_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/import_pass_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/index_health_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/inline_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/item_anchor_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/language_support_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/library_returns_its_results.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/live_plans_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_facades_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_fidelity_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_impl_members_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_beyond_the_basics_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_creates_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_into_an_existing_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_of_an_item_the_destination_imports_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_outside_facade_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_path_attribute_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_item_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_module_to_crate_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/move_to_crate_widening_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/multi_seam_extract_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/nested_module_move_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/plan_store_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/plan_store_resume_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/prelude_shadow_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/read_fields_through_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/read_fields_through_plan_lines.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/relative_visibility_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/rename_cross_file_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/reparent_module_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/reparent_module_beyond_the_basics_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/reparent_module_through_the_old_parents_import_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/repoint_call_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/repoint_call_plan_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/repoint_facade_imports_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/repoint_facade_imports_live_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/retarget_impl_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/retarget_impl_delegator_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/retarget_impl_plan_lines.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/same_crate_deep_check_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/same_crate_widening_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/sibling_module_paths_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/signature_assists_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/signature_rewrites_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/silent_server_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/spawn_record_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/static_check_item_anchors.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/test_module_reference_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/transactional_groups_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/unlinked_file_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/verify_by_support.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/wait_heartbeat_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/wedged_request_acceptance.rs` | runs a workspace binary | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-code-restructuring/tests/workspace_root_acceptance.rs` | spawns a child process; runs a workspace binary; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-code-restructuring.md` |
| `packages/tddy-git/tests/as_user_worktree.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |
| `packages/tddy-git/tests/bounded_remote_git.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |
| `packages/tddy-git/tests/branch_worktree_resolution.rs` | spawns a child process; runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-git.md` |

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-restructure-git-initial-discovery.md`)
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
