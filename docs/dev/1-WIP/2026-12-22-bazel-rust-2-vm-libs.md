# Changeset: Bazel for the Rust crates, streak 2 — build the VM and QEMU library crates with Bazel

**Date**: 2026-12-22
**Status**: 🚧 In Progress
**Type**: Feature (build infrastructure)
**Complexity**: 3 — six crates, three binaries; guest-booting tests are #[ignore]d and stay so
**Snapshot mode:** full
**PR**: [#1314](https://github.com/uppin/tddy-coder/pull/1314) · **Branch**: `feature/bazel-rust-2/vm-libs` · **Title**: `build(bazel): build the VM and QEMU library crates with Bazel (#bazel-rust-2 14/19)`

## Initial Discovery

See [`./2026-12-22-bazel-rust-2-vm-libs-initial-discovery.md`](./2026-12-22-bazel-rust-2-vm-libs-initial-discovery.md).

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- [`2026-12-22-bazel-vm-crates.md`](../todo/2026-12-22-bazel-vm-crates.md) — ✅ RESOLVED HERE (this node closes it; `/wrap-context-docs` deletes it)
- [`2026-12-22-bazel-protobuf-codegen-build-scripts.md`](../todo/2026-12-22-bazel-protobuf-codegen-build-scripts.md) — 🔶 partly: this node closes (6 rows); the record stays for the rest
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — informs, not resolved; nobody deletes it
- Code issues in this node's crates — **unrelated**: code-shape findings; this node adds Bazel files and changes Rust only where Bazel needs it. None is claimed by an open PR.

## Affected packages

- [`tddy-build-qemu`](../../../packages/tddy-build-qemu/)
- [`tddy-build-buildroot`](../../../packages/tddy-build-buildroot/)
- [`tddy-sandbox-qemu`](../../../packages/tddy-sandbox-qemu/)
- [`tddy-vm`](../../../packages/tddy-vm/)
- [`tddy-vm-build`](../../../packages/tddy-vm-build/)
- [`tddy-vm-testkit`](../../../packages/tddy-vm-testkit/)
- Bazel layer: `bazel/acceptance/vm-libs.txt`, root `BUILD.bazel`

## Related feature documentation

- PRD: [`docs/ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-vm-libs.md`](../../ft/build/1-WIP/PRD-2026-12-22-bazel-rust-2-vm-libs.md) (amends [`docs/ft/build/bazel.md`](../../ft/build/bazel.md) at wrap)
- Guide: [`docs/dev/guides/bazel.md`](../guides/bazel.md) · Skill: [`migration-to-bazel`](../../../.agents/skills/migration-to-bazel/SKILL.md)

## Summary and background

`build-qemu`, `build-buildroot`, `sandbox-qemu` (lib + bin), `vm`, `vm-build` (lib + bin), `vm-testkit`. Their tests that boot a guest are `#[ignore]`d (`./vm-tests`), so under Bazel they are reported as ignored — the same as under `./test`; the ones that spawn QEMU or docker unignored are excluded.

Streak `#bazel-rust-2` continues `#bazel-rust` (PRs #1292–#1304): it moves the crates that wait on `tddy-service` onto Bazel, wave by wave up the `cargo metadata` graph, and burns down the tests streak 1 excluded, one cause per PR. LiveKit/webrtc and Tauri are left to a later streak (`docs/dev/todo/2026-12-22-bazel-rust-3-native-sdks.md`, written by n19).

## Responsibility

- `packages/tddy-build-qemu/BUILD.bazel`
- `packages/tddy-build-buildroot/BUILD.bazel`
- `packages/tddy-sandbox-qemu/BUILD.bazel`
- `packages/tddy-vm/BUILD.bazel`
- `packages/tddy-vm-build/BUILD.bazel`
- `packages/tddy-vm-testkit/BUILD.bazel`
- `bazel/acceptance/vm-libs.txt` — this node's acceptance list
- one TODO per crate with excluded tests (`docs/dev/todo/2026-12-22-bazel-tests-<crate>.md`)
- its crates' entries in `//:cargo-files-off-bazel` (removed) and in the satellite tests' `test_data` (added) — n1's rule
- the rows of its crates in the cause TODOs (`2026-12-22-bazel-*.md`)

## Boundaries

- No `BUILD.bazel` for a crate outside this node, and no change to another node's `BUILD.bazel` beyond re-enabling a test that this node's crates unblock (lesson 38)
- Macro changes only for the options listed under Responsibility, each its own commit with defaults that keep existing callers unchanged
- No Rust change except a path lookup Bazel really needs (`CARGO_MANIFEST_DIR`, `include_str!`) or what Responsibility names, each kept cargo-green with a cargo test
- No CI job; no change to `Cargo.toml`, `Cargo.lock`, `flake.nix`, `./test` or `./dev`
- No test that runs git, a workspace binary, a sandbox or docker unless it passes as is — the mechanisms are `#bazel-rust-2` n4 (binaries), n3–n16 (stub git) and n5 (processes), in other units; such tests are `excluded` with a TODO naming the node that closes them

## Placement

**Streak:** `#bazel-rust-2` — n14 of 19
**Unit:** stack `sibling-sources` — position 7 of 10 (n1 · n2 · n7 · n9 · n10 · n12 · **n14** · n17 · n18 · n19)
**Base:** `feature/bazel-rust-2/sandbox-runner` (n12)
**Snapshot mode:** full — Bazel and Rust paths; `scripts/ci-web-only.ts` classifies them `full`, the worktree builds Rust normally
**Why stacked:** n12 — its crates depend on these targets (a behaviour need: they must build first); n9 — its crates depend on these targets (a behaviour need: they must build first); n2 — builds against `tddy-service` / `tddy-build`; n1 — its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data`

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n12 (#1313)` sandbox-runner (`feature/bazel-rust-2/sandbox-runner`) | Bazel targets for `tddy-model-registry`, `tddy-sandbox-runner`, `tddy-screen-sharing`, `tddy-sandbox-darwin`, `tddy-sandbox-testkit` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n9 (#1311)` daemon-kernel (`feature/bazel-rust-2/daemon-kernel`) | Bazel targets for `tddy-acp`, `tddy-coding-subagent`, `tddy-daemon-kernel`, `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-terminal-rpc`, `tddy-worktree-service`, `tddy-app-debug`, `tddy-host-service`, `tddy-tool-engine` | its crates depend on these targets (a behaviour need: they must build first) | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n2 (#1307)` codegen (`feature/bazel-rust-2/codegen`) | Bazel targets for `tddy-supervisor`, `tddy-build`, `tddy-service`; macro: `build_deps`; `build_script_srcs` | builds against `tddy-service` / `tddy-build` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |
| `n1 (#1306)` sibling-sources (`feature/bazel-rust-2/sibling-sources`) | `<name>-cargo-files` per crate, `//:cargo-files-off-bazel`, the satellite tests' `test_data` | its crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` | change its `BUILD.bazel` files, its macro options or its acceptance list — ask its owner |

## Draft PR contract

The first push of this PR — commit 2, never this PR's deliverable:

- `bazel/acceptance/vm-libs.txt`, the acceptance list below
- the TODO of every crate whose tests the list marks `excluded`, so the runner's `excluded` check passes and the only failure is the missing targets
- Red reason: the listed packages have no `BUILD.bazel`, so every label is unknown (`no such package`). `/green` adds the Bazel files in this same PR until the list passes.

## Green wave

**Wave:** 5 of 7
**Greenable independently:** once n12 (#1313), n9 (#1311), n2 (#1307) are green: `bazel build` of this node's targets needs theirs (a behaviour need, not only a surface)
**Concurrent with:** n15, n16
**Blocks:** n17

The streak's dependency edges (`⇐` behaviour need, `←` surface only):

    n1 sibling-sources: —
    n2 codegen: ← n1 (surface)
    n3 git-seam: —
    n4 test-bins: —
    n5 process-tests: —
    n6 serde-order: —
    n7 service-clients: ⇐ n2  ← n1 (surface)
    n8 git-stub-local: ⇐ n3
    n9 daemon-kernel: ⇐ n7  ← n1 (surface)
    n10 workflow-recipes: ⇐ n7  ← n1, n2 (surface)
    n11 git-stub-remotes: ⇐ n8
    n12 sandbox-runner: ⇐ n9  ← n1 (surface)
    n13 git-stub-diff: ⇐ n11
    n14 vm-libs: ⇐ n12, n9, n2  ← n1 (surface)
    n15 restructuring-tests: ⇐ n4, n13
    n16 git-stub-merge: ⇐ n13  ← n8 (surface)
    n17 session-crates: ⇐ n14, n10, n12  ← n1 (surface)
    n18 agent-launch: ⇐ n17  ← n1 (surface)
    n19 zed-cmake: ⇐ n17, n12, n9, n2  ← n1 (surface)

Stacks: `sibling-sources` n1 · n2 · n7 · n9 · n10 · n12 · n14 · n17 · n18 · n19 — waves 1 1 2 3 3 4 5 6 7 7; `git-seam` n3 · n4 · n8 · n11 · n13 · n15 · n16 — waves 1 1 2 3 4 5 5; standalone n5, n6. Streak order = the waves concatenated, blockers first (transitive dependents in brackets) — wave 1: n1 (9), n2 (8), n3 (5), n4 (1), n5 (0), n6 (0); wave 2: n7 (7), n8 (4); wave 3: n9 (5), n10 (3), n11 (3, after n10: its earliest dependency is later); wave 4: n12 (4), n13 (2); wave 5: n14 (3), n15 (0), n16 (0, after n15 for the same reason); wave 6: n17 (2); wave 7: n18 (0), n19 (0). The zed node is last, as the brief asked; the git stack ends on its last stub node, after which no test runs real git.
Flattening: n4 above n3, n8 above n4, n10 above n9, n12 above n10, n16 above n15, n19 above n18 only because a stack is a line — each pair could be greened in parallel.

## Scope

- [ ] Bazel targets for `tddy-build-qemu`, `tddy-build-buildroot`, `tddy-sandbox-qemu`, `tddy-vm`, `tddy-vm-build`, `tddy-vm-testkit` through `tddy_rust_crate`, features as cargo resolves them
- [ ] `bazel/acceptance/vm-libs.txt` passes with `scripts/bazel-acceptance.sh`, without nix on `PATH`
- [ ] `scripts/bazel-acceptance.sh --all` still passes (no earlier list regressed)
- [ ] Every excluded test recorded in its crate's TODO with the reason it failed when run
- [ ] Lessons recorded in the `migration-to-bazel` skill
- [ ] cargo, nix, `./test` and CI unchanged — the PR's CI run is green

## Technical changes

### State A

After n12: Bazel builds and tests every crate of the earlier nodes. This node's crates have no `BUILD.bazel`; they are in `//:cargo-files-off-bazel`.

### State B

`scripts/bazel-acceptance.sh bazel/acceptance/vm-libs.txt` passes (and `--all`): every crate below builds under Bazel, every planned test target is green, every excluded test is recorded in a TODO with the cause it failed for.

### Delta

| Crate | Targets | In-crate tests | `tests/*.rs` | Features (cargo-resolved) | Workspace deps (normal · build) | Build script |
|---|---|---|---|---|---|---|
| [`tddy-build-qemu`](../../../packages/tddy-build-qemu/) | lib | 7 | 1 | — | `tddy-build` | — |
| [`tddy-build-buildroot`](../../../packages/tddy-build-buildroot/) | lib | 11 | 1 | — | `tddy-build` | — |
| [`tddy-sandbox-qemu`](../../../packages/tddy-sandbox-qemu/) | lib · bin `tddy-sandbox-qemu` | 0 | 3 | — | `tddy-fs`, `tddy-sandbox`, `tddy-sandbox-runner` | — |
| [`tddy-vm`](../../../packages/tddy-vm/) | lib | 17 | 32 | — | `tddy-build`, `tddy-build-qemu`, `tddy-fs`, `tddy-host-service`, `tddy-rpc`, `tddy-service`, `tddy-task` | — |
| [`tddy-vm-build`](../../../packages/tddy-vm-build/) | lib · bin `tddy-vm-build` | 0 | 4 | — | `tddy-core`, `tddy-fs`, `tddy-vm` | — |
| [`tddy-vm-testkit`](../../../packages/tddy-vm-testkit/) | lib | 0 | 6 | — | `tddy-vm` | — |

## Green steps

Numbered; `/green` works them in order and ticks them here and in the PR's Progress section.

1. [ ] Rebase onto `feature/bazel-rust-2/sandbox-runner` (`/pr-stack-rebase`) and check the predecessor is green there: `scripts/bazel-acceptance.sh bazel/acceptance/sandbox-runner.txt`. Then run this node's list: every label is unknown (`no such package`) — the red the contract promised.
2. [ ] Write one `packages/<crate>/BUILD.bazel` per crate (`tddy_rust_crate`): workspace deps by label from the Delta table, `crate_features` from `cargo metadata`'s resolve graph (lesson 15; a self dev-dependency with features counts, lesson 20), `bins` / `alias` for binaries (lessons 25, 28), `unit_tests = False` where the Delta table says so (lesson 29). Order: dependencies first, `tddy-build-qemu` → `tddy-build-buildroot` → `tddy-sandbox-qemu` → `tddy-vm` → `tddy-vm-build` → `tddy-vm-testkit`.
3. [ ] Confirm the `#[ignore]`d guest tests stay ignored under Bazel (`bazel test` passes with them reported ignored); never pass `--test_arg=--ignored`.
4. [ ] Rewrite `2026-12-22-bazel-vm-crates.md`: the libraries are on Bazel; what remains is the guest-booting tests (`./vm-tests`), which keep running outside Bazel — rename the record to the tests TODOs (`2026-12-22-bazel-tests-tddy-vm*.md`) and delete the cause record at wrap.
5. [ ] Take every planned `excluded_tests` entry out, run the list once, and put back only the files that fail (lesson 34); tell a sandbox cause from a build cause with `--spawn_strategy=local` (lesson 31). An in-crate test that needs a host tool is skipped by full name (`unit_test_skips`, lesson 24). Rewrite each crate's TODO to the final set and its real causes.
6. [ ] A third-party build script that fails: a `crate.annotation` in `MODULE.bazel` only after it actually failed (lesson 19); more than an annotation → exclude the crate, write its TODO and tell the orchestrator at once (skill rule).
7. [ ] Diff `bazel query 'kind(rust_test, //packages/<crate>:all)'` against the list's `test` lines for every crate, and add the zero-test `-unit` targets the screen missed (lessons 27, 28).
8. [ ] Negative control on one crate with an `fs_port.rs` guard: plant `std::fs::read("x")` in its `src/lib.rs`, run `test-fs_port`, expect a failure naming the line, restore (lesson 13).
9. [ ] n1's rule: these crates leave `//:cargo-files-off-bazel` and their `-cargo-files` join the satellite tests' `test_data` (`packages/tddy-daemon-extensions/BUILD.bazel`); `test //packages/tddy-daemon-extensions:test-livekit_is_a_satellite` stays green.
10. [ ] Re-enable what these crates unblock (lesson 38): `grep -rn 'excluded crate tddy-build-qemu\|excluded crate tddy-build-buildroot\|excluded crate tddy-sandbox-qemu …' docs/dev/todo` (every crate of this node), and `unit_tests = False` crates whose blocker is now on Bazel; move each back and add it to this node's list.
11. [ ] `scripts/bazel-acceptance.sh bazel/acceptance/vm-libs.txt`, then `scripts/bazel-acceptance.sh --all`.
12. [ ] Update the cause TODOs (`2026-12-22-bazel-protobuf-codegen-build-scripts.md` and the others naming these crates): drop the rows of the crates now on Bazel; a record with no row left is ✅ RESOLVED HERE.
13. [ ] Record every lesson in the skill (§ Lessons learned, newest last, with this PR's number); the guide's *What is not on Bazel* and `docs/ft/build/bazel.md`'s status line are updated at wrap.
14. [ ] Commit, push (`git push origin HEAD`); CI's cargo run is the proof nothing in cargo broke.

## Testing plan

**Level:** build + test targets under Bazel, run by `scripts/bazel-acceptance.sh`. The acceptance is that the crates' **existing** tests run, unchanged, under Bazel; a Rust change (where Responsibility allows one) carries its own cargo test.
**Why this level:** the deliverable is a build; its only observable behaviour is that the targets build and the tests pass in Bazel's sandbox without nix. A cargo test cannot observe that.
**Regression:** `--all` re-runs every earlier list; CI's cargo run proves the Bazel files broke nothing in the cargo build.

## Acceptance tests

**Check:** `scripts/bazel-acceptance.sh bazel/acceptance/vm-libs.txt` (exit 0), then `scripts/bazel-acceptance.sh --all`.

**Red (pass 2, 2026-12-22):** `scripts/bazel-acceptance.sh bazel/acceptance/vm-libs.txt` exits 1: every label of the 6 packages without a `BUILD.bazel` is `no such package`; the runner's `excluded` check passes against the crates' TODO files (3 written or extended), so the missing targets are the only failure.

`bazel/acceptance/vm-libs.txt`:

```
# build(bazel): build the VM and QEMU library crates with Bazel (#bazel-rust-2 14/19)
# Checked with: scripts/bazel-acceptance.sh bazel/acceptance/vm-libs.txt
build //packages/tddy-build-qemu:tddy-build-qemu
test  //packages/tddy-build-qemu:tddy-build-qemu-unit
test  //packages/tddy-build-qemu:test-example_qemu_image
build //packages/tddy-build-buildroot:tddy-build-buildroot
test  //packages/tddy-build-buildroot:tddy-build-buildroot-unit
test  //packages/tddy-build-buildroot:test-example_os_image
build //packages/tddy-sandbox-qemu:tddy-sandbox-qemu
build //packages/tddy-sandbox-qemu:bin-tddy-sandbox-qemu
test  //packages/tddy-sandbox-qemu:tddy-sandbox-qemu-unit
test  //packages/tddy-sandbox-qemu:test-argv_unit
test  //packages/tddy-sandbox-qemu:test-fs_port
test  //packages/tddy-sandbox-qemu:test-sandbox_qemu_cli_acceptance
build //packages/tddy-vm:tddy-vm
test  //packages/tddy-vm:tddy-vm-unit
test  //packages/tddy-vm:test-cloud_init_unit
test  //packages/tddy-vm:test-fs_port
test  //packages/tddy-vm:test-list_vm_images_unit
test  //packages/tddy-vm:test-qemu_arch_args_unit
test  //packages/tddy-vm:test-qemu_args_unit
test  //packages/tddy-vm:test-registry_unit
test  //packages/tddy-vm:test-vm_derived_hosts_acceptance
test  //packages/tddy-vm:test-vm_host_lifecycle_acceptance
test  //packages/tddy-vm:test-vm_registry_acceptance
test  //packages/tddy-vm:test-vm_run_record_acceptance
test  //packages/tddy-vm:test-vm_service_acceptance
test  //packages/tddy-vm:test-vm_start_seed_unit
excluded packages/tddy-vm/tests/bake_provisioning_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/build_image_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/chained_overlay_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/cloud_init_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/cloud_init_library_paths_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/image_chain_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/image_chain_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/image_import_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/library_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/no_disk_flattening_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/relative_library_root_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/serial_shell_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/tddy_host_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/tddy_host_vm_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/tddy_host_vm_rpc.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/vm_boot_control_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/vm_keypair_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/vm_library_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/vm_login_seed_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
excluded packages/tddy-vm/tests/vm_manifest_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md
build //packages/tddy-vm-build:tddy-vm-build
build //packages/tddy-vm-build:bin-tddy-vm-build
test  //packages/tddy-vm-build:tddy-vm-build-unit
test  //packages/tddy-vm-build:test-fs_port
excluded packages/tddy-vm-build/tests/build_image_cli_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-build.md
excluded packages/tddy-vm-build/tests/cloud_init_cli_acceptance.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-build.md
excluded packages/tddy-vm-build/tests/cloud_init_layer_parent_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-build.md
build //packages/tddy-vm-testkit:tddy-vm-testkit
test  //packages/tddy-vm-testkit:tddy-vm-testkit-unit
test  //packages/tddy-vm-testkit:test-bake_cache_unit
test  //packages/tddy-vm-testkit:test-env_file_unit
test  //packages/tddy-vm-testkit:test-guest_command_output_unit
test  //packages/tddy-vm-testkit:test-ssh_retry_unit
excluded packages/tddy-vm-testkit/tests/layout_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-testkit.md
excluded packages/tddy-vm-testkit/tests/recipes_unit.rs docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-testkit.md
```

### Excluded tests

| Test | Why it is left out (grep screen) | TODO |
|---|---|---|
| `packages/tddy-vm/tests/bake_provisioning_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/build_image_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/chained_overlay_unit.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/cloud_init_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/cloud_init_library_paths_unit.rs` | needs docker | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/image_chain_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/image_chain_unit.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/image_import_unit.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/library_unit.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/no_disk_flattening_acceptance.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/relative_library_root_unit.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/serial_shell_unit.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/tddy_host_unit.rs` | runs git | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/tddy_host_vm_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/tddy_host_vm_rpc.rs` | spawns a child process; reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/vm_boot_control_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/vm_keypair_unit.rs` | writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/vm_library_acceptance.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/vm_login_seed_unit.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm/tests/vm_manifest_unit.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm.md` |
| `packages/tddy-vm-build/tests/build_image_cli_acceptance.rs` | needs docker | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-build.md` |
| `packages/tddy-vm-build/tests/cloud_init_cli_acceptance.rs` | spawns a child process; writes and runs an executable | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-build.md` |
| `packages/tddy-vm-build/tests/cloud_init_layer_parent_unit.rs` | spawns a child process | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-build.md` |
| `packages/tddy-vm-testkit/tests/layout_unit.rs` | needs a sandbox | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-testkit.md` |
| `packages/tddy-vm-testkit/tests/recipes_unit.rs` | reads sibling packages | `docs/dev/todo/2026-12-22-bazel-tests-tddy-vm-testkit.md` |

## Decisions & trade-offs

- **Operator goal (2026-12-22):** all Rust code under Bazel eventually; every exclusion is backlog. Keep each change minimal: a Bazel layer plus deps nix would normally provide; restructure code only where Bazel needs it.
- **Rules carried from `#bazel-rust`:** no Bazel PR check, CI stays nix + cargo; Bazel runs on this host only; shared `--disk_cache`; never `CARGO_INCREMENTAL=0`, never `--no-verify`.
- **AFK mandate (orchestrator, 2026-12-22):** design forks take the recommended option and record it here; 6e (acceptance-list review) self-approved against these rules.
- **Acceptance = a label list.** `bazel/acceptance/<node>.txt` is the node's failing test; `scripts/bazel-acceptance.sh` checks it and `--all` re-checks every earlier list.
- **Exclusions are a grep screen until run** (lesson 34): the implementer runs every planned exclusion once and keeps only what fails.
- **Git across the two stacks (D1, 2026-12-22):** the stub nodes (n3 · n8 · n11 · n13 · n16) are in the `git-seam` stack, not this one, so a test of a crate moved here that runs git is `excluded` with a TODO naming the stub node it needs, as planned. Whichever of this node and the git-stack node lands second reconciles: it adds `//packages/tddy-git-exec` to the moved crate's `deps` (n3), lets the macro's `git_stub` default (n8) apply, and drops each `excluded` line whose test now passes on the stub or behind its `host_git_until` marker.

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

- [x] Record initial discovery (`2026-12-22-bazel-rust-2-vm-libs-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (self-approved under the AFK mandate, orchestrator 2026-12-22)
- [x] TDD Red — write failing unit/integration tests (n/a: a Bazel-layer node; its acceptance list is its red)
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' Bazel lists and cargo tests (`./test -p {package}` where Rust changed) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt` where Rust changed)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
