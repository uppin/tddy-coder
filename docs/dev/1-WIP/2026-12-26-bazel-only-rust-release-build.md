# Changeset: Build the release set, the CI binaries and the web fixtures with Bazel

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Architecture Change
**Complexity**: 4 — root scripts, two CI workflows, the crate macro and the two VM guest recipes
**Snapshot mode:** full
**Streak:** `#bazel-only-rust` 1/16
**PR:** [#1398](https://github.com/uppin/tddy-coder/pull/1398)

## Initial Discovery

[2026-12-26-bazel-only-rust-release-build-initial-discovery.md](./2026-12-26-bazel-only-rust-release-build-initial-discovery.md)

## Affected Packages

- **tddy-vm** (`packages/tddy-vm`): the tddy host guest installs what `./release` needs
- **tddy-vm-testkit** (`packages/tddy-vm-testkit`): a dist directory no longer needs a nix loader closure; the builder guest installs what `./release` needs
- **tddy-livekit** (`packages/tddy-livekit`): its examples get Bazel targets
- **tddy-e2e** (`packages/tddy-e2e`): script contracts that pin `cargo build` wording; the rpc_demo example target
- **tddy-discovery** (`packages/tddy-discovery`): the discover example target

## Related Feature Documentation

- [PRD-2026-12-26-bazel-only-rust-release-build.md](../../ft/build/1-WIP/PRD-2026-12-26-bazel-only-rust-release-build.md)
- [build/snapshot-release.md](../../ft/build/snapshot-release.md)
- [build/bazel.md](../../ft/build/bazel.md)

## Summary

`scripts/bazel-bins.sh` is the only thing that builds a shipped binary. `target/debug` and `target/release` are staging directories holding copies, so `install`, `publish.sh`, the dev configs and the test fixtures keep their paths. Binaries link against the Bullseye sysroot and the system loader, so no nix closure is packed.

## Background

Operator decision, 2026-12-26: Bazel becomes the only thing that builds Rust. `./release`, `Rust build`, `Rust build (arm64)` and the web shards each run `cargo build` and then copy binaries by name. Bazel already builds every one of those crates, but not the `examples/*.rs`, and nothing maps a shipped binary name to its Bazel label.

## Responsibility

This PR owns:

- `bazel/binaries.tsv`: the one table of `name → label → sets` (`release`, `dist`, `dev`, `fixtures`)
- `scripts/bazel-bins.sh --profile debug|release (--set <set> | --bin <name>…) --out <dir>`: builds and stages binaries under their Cargo names
- `tddy_rust_crate(examples = {…})`: an `example-<name>` target per Cargo example
- `./release` (without `--desktop`), the `Rust build` and `Rust build (arm64)` jobs, and the two fixture steps of `web.yml`
- `BuiltBinaries::from_dist_dir` accepting a dist directory without `nix-closure.tar.gz`
- a `profile` input on a manual CI run, so a branch can run the jobs that otherwise run only on master
- what `./release` needs in both VM guests that run it (the tddy host recipe in `tddy-vm`, the builder guest in `tddy-vm-testkit`): `pkg-config`, a bazelisk pinned by version and SHA-256, the guest's `user.bazelrc`

## Boundaries

This PR does not touch:

- `./release --desktop` and the Snapshot desktop jobs (desktop-bundle)
- `./test`, `./web-dev`, `./run-index-daemon`, `./snapshot-mode` (dev-scripts)
- the Snapshot package jobs, which keep running patchelf on the new binaries unchanged (snapshot-packages)
- the VM test commands, and removing the second (cargo) build of `tddy-sandbox-runner` in the builder guest (vm-tests, #1407)

## Placement

**Streak:** `#bazel-only-rust` — 1 of 16
**Unit:** stack `release-build` — position 1 of 3 (**1/16** · 11/16 · 12/16)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust
**Why a stack root:** it needs no other node; 11/16 dev-scripts (#1408), 12/16 snapshot-packages (#1409) build on it.

## Dependencies

None. This PR needs nothing another open PR of the streak delivers.

## Draft PR contract

The first push of this PR carries the surface below and the failing tests under *Acceptance tests*. The same PR then implements it; it must not merge in that state.

- `scripts/bazel-bins.sh`: usage, exit statuses; body to implement
- `bazel/binaries.tsv`: the complete table
- `scripts/bazel-run.sh`: complete
- the `profile` input of a manual CI run (`ASKED` in `scripts/ci-profile.sh`): specified by the tests

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test drives this node's own files, with a stand-in `bazel` where a build would run
**Concurrent with:** 2/16 capability-tests (#1399), 3/16 desktop-linux (#1400), 4/16 rust-analyzer-tests (#1404), 5/16 excluded-tests (#1401), 6/16 rust-lint (#1402), 7/16 bazel-test-shards (#1403), 8/16 restructure-bazel (#1405), 9/16 coverage-bazel (#1406), 10/16 vm-tests (#1407)
**Blocks:** 11/16 dev-scripts (#1408): the launchers stage the `dev` set into `target/debug`; 12/16 snapshot-packages (#1409): the jobs package those files as they are

The streak's dependency edges (all of them behaviour needs):

    1/16 release-build ⇒ 11/16 dev-scripts, 12/16 snapshot-packages
    2/16 capability-tests ⇒ 13/16 livekit-tests
    3/16 desktop-linux ⇒ 14/16 desktop-bundle
    1/16 … 14/16 ⇒ 15/16 drop-cargo ⇒ 16/16 single-api-build   (15 and 16 are cut from master after 1–14 land)
    4/16, 5/16, 6/16, 7/16, 8/16, 9/16, 10/16: no edge to another open PR

## Prerequisites

### ⚠ DURING — [2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md](../todo/2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md)

`bazel/binaries.tsv` replaces the copies in `release` and `ci.yml`; `install`'s own list stays and a test compares the two.

### ⚠ DURING — [2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md](../todo/2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md)

The web shards still trigger on the same paths; recorded, not fixed here.

## Scope

- [x] Implement `scripts/bazel-bins.sh`: read `bazel/binaries.tsv`, run Bazel once with every label, copy each output (dereferenced, mode 755) to its Cargo name; examples go to `examples/`.
- [x] Add `examples` to `tddy_rust_crate` in `bazel/rust.bzl` and declare the four example targets; add their `build` lines to `bazel/acceptance/`.
- [x] Make `from_dist_dir` treat a missing `nix-closure.tar.gz` as `loader_closure: None`.
- [x] Switch `./release` to the script; it no longer needs the nix shell unless `--desktop` is given.
- [x] Switch `rust-build` and `rust-build-arm64`: disk reclaim, the Bazel cache restore from `bazel.yml`, `scripts/bazel-bins.sh`; drop the closure step, `webrtc-prebuilt` and rust-cache from both. The arm64 job is Bazel's first linux-aarch64 CI run: fix what it finds.
- [x] Switch the two `web.yml` steps, with the same cache restore; keep the step names `master-release-ci.test.ts` pins.
- [x] Update `master-release-ci.test.ts`, `webrtc-prebuilt.test.ts`, the four `tddy-e2e` shipping tests and `ci.yml`'s script-test list.
- [ ] Read the asked-for profile in `scripts/ci-profile.sh` and pass it from `ci.yml`'s new input through the build gate. Then run CI on this branch with `profile=release` and make every job this PR changes pass there before it lands. A manual run publishes nothing: `snapshot.yml` publishes pushes only.
- [x] Give both VM guests what `./release` needs, so no caller of it is left that cannot run it.
- [x] Every acceptance test passes and joins the *CI script tests* list where it is a script test
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

13 cargo packages in `release:73-86`, `cargo build --workspace --bins --examples` in two CI jobs, two `cargo build` steps in `web.yml`. `rust-build` packs a nix loader closure and fails when `ldd` shows no `/nix/store` path.

### State B (Target)

`scripts/bazel-bins.sh` is the only thing that builds a shipped binary. `target/debug` and `target/release` are staging directories holding copies, so `install`, `publish.sh`, the dev configs and the test fixtures keep their paths. Binaries link against the Bullseye sysroot and the system loader, so no nix closure is packed.

### Delta (What's Changing)

- **tddy-vm** (`packages/tddy-vm`): the tddy host guest installs what `./release` needs
- **tddy-vm-testkit** (`packages/tddy-vm-testkit`): a dist directory no longer needs a nix loader closure; the builder guest installs what `./release` needs
- **tddy-livekit** (`packages/tddy-livekit`): its examples get Bazel targets
- **tddy-e2e** (`packages/tddy-e2e`): script contracts that pin `cargo build` wording; the rpc_demo example target
- **tddy-discovery** (`packages/tddy-discovery`): the discover example target
- **CI and scripts**: see *Responsibility*.

## Implementation Milestones

1. [x] Implement `scripts/bazel-bins.sh`: read `bazel/binaries.tsv`, run Bazel once with every label, copy each output (dereferenced, mode 755) to its Cargo name; examples go to `examples/`.
2. [x] Add `examples` to `tddy_rust_crate` in `bazel/rust.bzl` and declare the four example targets; add their `build` lines to `bazel/acceptance/`.
3. [x] Make `from_dist_dir` treat a missing `nix-closure.tar.gz` as `loader_closure: None`.
4. [x] Switch `./release` to the script; it no longer needs the nix shell unless `--desktop` is given.
5. [x] Switch `rust-build` and `rust-build-arm64`: disk reclaim, the Bazel cache restore from `bazel.yml`, `scripts/bazel-bins.sh`; drop the closure step, `webrtc-prebuilt` and rust-cache from both. The arm64 job is Bazel's first linux-aarch64 CI run: fix what it finds.
6. [x] Switch the two `web.yml` steps, with the same cache restore; keep the step names `master-release-ci.test.ts` pins.
7. [x] Update `master-release-ci.test.ts`, `webrtc-prebuilt.test.ts`, the four `tddy-e2e` shipping tests and `ci.yml`'s script-test list.
8. [ ] Read the asked-for profile in `scripts/ci-profile.sh` and pass it from `ci.yml`'s new input through the build gate. Then run CI on this branch with `profile=release` and make every job this PR changes pass there before it lands. A manual run publishes nothing: `snapshot.yml` publishes pushes only.

## Testing Plan

**Test level:** integration for the scripts, run against a stand-in `bazel` that records its arguments; unit for the Rust types.
The real builds are exercised by the PR's own checks. No cargo runs on the planning host: Rust is built and tested with Bazel, scripts with Bun.

## Acceptance Tests

### Written and failing

Every test below was run and fails because this PR's implementation is missing, except those marked ✓, which pin what already holds.

- `packages/tddy-vm-testkit/tests/dist_directory_unit.rs`
  - line 28: a_dist_directory_without_a_loader_closure_is_complete
  - ✓ line 40: a_dist_directory_with_a_loader_closure_carries_it
  - ✓ line 56: a_dist_directory_missing_a_binary_is_refused_and_the_binary_is_named
- `scripts/bazel-bins.test.ts`
  - line 61: a release build compiles with -c opt and stages each binary under its Cargo name
  - line 79: a debug build does not optimise
  - line 91: an example is staged under examples/
  - line 104: a staged binary is a writable, executable file of its own, not a link into Bazel's output
  - line 118: a set nobody defined is refused before Bazel runs
  - line 131: a binary nobody listed is refused before Bazel runs
  - line 144: a failed build stages nothing and fails
  - line 156: a binary Bazel reports but did not write fails the run and is named
  - ✓ line 170: the dist set is exactly what install ships, plus the supervisor
- `scripts/master-jobs-on-a-branch.test.ts`
  - line 24: builds release when it asks for it
  - ✓ line 28: builds debug when it asks for nothing
  - line 32: is refused when it asks for a profile nobody defined
  - line 41: offers the profile as an input, and the build gate hands it on
- `scripts/release-build-ci.test.ts`
  - line 27: ./release stages the release set through scripts/bazel-bins.sh and runs no cargo
  - line 36: both Rust build jobs stage their binaries through scripts/bazel-bins.sh and run no cargo
  - line 46: the dist artifact carries no nix loader closure: its binaries use the system loader
  - line 55: the web shards stage tddy-coder and echo_server through scripts/bazel-bins.sh
  - line 65: the echo_server example is a Bazel target
  - line 65 onward, added while implementing: the Rust build and the web shards restore the Bazel cache under the keys `bazel.yml` saves; Bazel compiles in the version the manifests declare
- `packages/tddy-vm/tests/tddy_host_unit.rs`
  - line 418: installs_the_pinned_bazelisk_before_running_release
  - line 447: pins_a_distinct_bazelisk_checksum_for_each_guest_architecture
  - line 473: installs_pkg_config_for_the_release_build
  - line 489: builds_the_release_without_the_nix_profile
  - line 504: turns_on_the_ci_bazel_config_in_the_guest_before_release
  - line 522: keeps_the_hosts_bazel_settings_out_of_the_guest_checkout
  - line 556: installs_a_download_whose_checksum_matches_the_pin
  - line 575: fails_the_bake_when_the_bazelisk_checksum_differs
- `packages/tddy-vm-testkit/tests/recipes_unit.rs`
  - line 250: gives_only_the_builder_what_the_release_build_needs
  - line 280: installs_the_launcher_in_the_booted_builder_before_running_release
  - line 294: builds_the_release_in_the_builder_without_the_nix_profile
  - line 310: keeps_the_hosts_bazel_settings_out_of_the_builder

## Technical Debt & Production Readiness

None recorded yet.

## Decisions & Trade-offs

- The binaries are copied, not symlinked: on Linux `current_exe()` resolves links, and the daemon finds its siblings beside its own executable.
- A tab-separated table and a bash script, not a TypeScript one: `./release` must run where neither nix nor bun is installed.
- **Master-only jobs can be run from a branch.** Six CI jobs (four snapshot jobs, two cache feeds) run only with the release profile, which only master gets, so a pull request that breaks one cannot see it. The input belongs here because this PR owns what the release profile builds.
- **Where the operator's green-master scope went (2026-12-26):** the release-configuration check on pull requests and its canary are 7/16 bazel-test-shards; the list of every job a push to master runs, with its owner, and the streak's done criterion are in the backlog entry this PR carries for 15/16 drop-cargo.
- **The VM guests' `./release` is fixed here, not in 10/16 vm-tests (orchestrator, 2026-12-26).** This PR changes what `./release` needs, so it must not leave master with two callers that cannot run it (`tddy-vm`'s tddy host recipe and `tddy-vm-testkit`'s builder guest). 10/16 (#1407) still owns removing the builder guest's second build.
- **One bazelisk pin**, in `tddy_vm::tddy_host`; `tddy-vm-testkit` already depends on `tddy-vm`, so it adds no dependency. v1.31.0, the SHA-256 of each download checked against the release's published digest.
- **The builder installs the launcher twice over:** at bake time and before each run. A prepared base is never re-baked on its own, so a builder baked before this change would otherwise have no launcher.
- **The guests build under the repository's `ci` Bazel config** (no disk cache, download retries, a longer crate resolution timeout), and the host's `user.bazelrc` is not copied in. Guest disk and memory sizes are unchanged.
- **The version is compiled in by the macro:** rules_rust defaults `CARGO_PKG_VERSION` to 0.0.0, and the binaries report 0.1.0 as the manifests declare.
- **Example targets are `testonly`**, because they use dev dependencies.
- **`Rust build` also builds the `release` set** (which adds `tddy-sandbox-app`) and no longer compiles the other workspace binaries and examples; lint and the Bazel check compile those.
- **`Rust build (arm64)` installs no nix**; `Rust build` keeps it, as the writer of the nix cache.
- **The Bazel setup of a job is a composite action**, `.github/actions/bazel-setup`, restoring `bazel.yml`'s repository cache under the same keys.
- **The two cache feed jobs stay** although nothing restores their `build` and `build-arm64` keys now; 15/16 drop-cargo removes them.

## Refactoring Needed

None recorded yet.

## Validation Results

2026-12-26, on the planning host (Linux x86_64). No cargo ran.

- `bun test` over `ci.yml`'s *CI script tests* list: 347 pass, 2 fail. Both failures are the `prebundledDeps` tests, which need `node_modules`, absent in this worktree.
- `bazel test --test_tag_filters=-qemu //packages/tddy-vm:all //packages/tddy-vm-testkit:all`: 30 of 30 targets pass (the qemu targets are excluded).
- `bazel test` of the 10 `tddy-e2e` script-contract targets and `//tools/flat-dependencies:all`: pass.
- Clippy `-Dwarnings` and rustfmt: clean on `tddy-vm`, `tddy-vm-testkit`, the `tddy-e2e` library and three shipping tests, and the four examples.
- `scripts/bazel-bins.sh --profile debug` staged `tddy-askpass`, `tddy-git-clone` and `examples/echo_server`, mode 755, and the first two ran.
- `scripts/bazel-bins.sh --profile release` built `tddy-coder` and `tddy-daemon` (`-c opt`): both use the system loader `/lib64/ld-linux-x86-64.so.2`, need at most GLIBC 2.25, have no RPATH and contain no `/nix/store` string.
- The guest install command ran under `dash` with stand-ins: a differing download exits 1 before the next step, a matching one installs, an installed launcher downloads nothing, an unknown architecture exits 1; the real amd64 download passes its check.
- Not run: CI. Only CI can check arm64, the composite action and the workflows. Only a real guest boot can prove that a clean Debian guest has every host tool the Bazel build calls, and that the guest disk and memory sizes fit it.

## TODO

- [x] Record initial discovery
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` (Step 2b)
- [x] Create PRD
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting on the touched crates
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
