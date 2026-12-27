# Changeset: Bazel is the only thing that builds Rust

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Migration
**Complexity**: 5/5 — the required test and lint checks, every workflow, the nix shell, AGENTS.md, guides, skills and commands
**Snapshot mode:** full

Requirements: [the streak's record of this node](../todo/2026-12-26-drop-cargo-after-every-build-is-on-bazel.md)
(operator decision of 2026-12-26: "Cargo dropped and bazel the only thing that builds rust").

## State A

`Rust tests` and `Rust lint`, two of the three checks the `master` ruleset requires, run cargo in `ci.yml`:
three nextest shards, an archive build, six e2e shards and two sums. Bazel runs the same tests in `bazel.yml`,
on `master` and when a `#forcebazel` comment asks, and blocks nothing.

## State B

`bazel.yml` runs on every ready pull request. Its sum is the check `Rust tests` and its lint is the check
`Rust lint`. No workflow, action or script of the repository builds Rust with cargo, a guard keeps it so, and
the documents name Bazel.

## Responsibility

- `bazel.yml` as the required Rust test and lint checks; the cargo jobs, their caches, configuration and scripts removed
- `scripts/cargo-free.ts`, the guard
- the Rust entries of `flake.nix`
- the policy in AGENTS.md, the guides, the skills and the commands

## Boundaries

- `Cargo.toml` and `Cargo.lock` stay: crate_universe resolves the crates from them, and rust-analyzer reads them.
- The product code that builds users' cargo projects stays, the cargo capture of `tddy-tools analyze coverage` included.
- The dual API builds (`cfg(tddy_bazel_api)`) are single-api-build's, 16/16.

## Placement

**Streak:** `#bazel-only-rust` — 15 of 16
**Unit:** stack `drop-cargo` — position 1 of 2 (drop-cargo · single-api-build)
**Base:** `master`
**Why stacked:** single-api-build removes the cargo half of code that must build with cargo until this lands

## Dependencies

| PR | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1405 | the restructure engine and the index work in a Bazel workspace | nothing in the repository needs cargo to restructure | change the engine |
| #1411 | the desktop bundles are built by Bazel | `cargo-tauri` leaves the nix shell | change the bundles |
| #1435 | the tests hold the ports they use | a required check must not go red on a port race | touch the tests |
| #1441 | the QEMU tests run in the Bazel shards | they stay behind a required check | change how they run |

## Draft PR contract

The three test files below, red, with this changeset.

## Green wave

**Greenable independently:** yes. **Blocks:** 16/16.

## Prerequisites

- ✅ RESOLVED HERE — [drop cargo after every build is on Bazel](../todo/2026-12-26-drop-cargo-after-every-build-is-on-bazel.md): the 15/16 half; the 16/16 half stays until that PR lands
- ✅ RESOLVED HERE — [the Rust lint](../todo/2026-12-26-drop-cargo-takes-over-the-rust-lint.md)
- ✅ RESOLVED HERE, by a decision — the coverage harness, `docs/dev/todo/2026-12-26-drop-cargo-takes-over-the-coverage-harness.md`: the cargo capture stays, because it serves users' projects
- ✅ RESOLVED HERE — the compile timings summary, `docs/dev/todo/2026-10-04-confirm-compile-timings-summary-on-ci.md`, and the e2e leg's compile, `docs/dev/todo/2026-10-04-split-e2e-leg-compile-by-test-target.md`: the jobs are gone
- ✅ RESOLVED HERE — Bazel 9 feasibility, `docs/dev/todo/2026-11-28-bazel9-feasibility.md`: answered by the operator's decision

## Acceptance tests

- [ ] `scripts/rust-tests-ci.test.ts`: the required checks are Bazel's, and nothing of the cargo checks is left
- [ ] `scripts/cargo-free.test.ts`: the guard finds a cargo build, and finds none in this repository
- [ ] `scripts/bazel-policy-docs.test.ts`: the documents and the nix shell name one way to build

## TODO

- [x] Create changeset
- [x] Create failing acceptance tests
- [ ] CI: the required checks on Bazel, the cargo jobs removed
- [ ] The guard
- [ ] The nix shell
- [ ] AGENTS.md, guides, skills and commands
- [ ] Compare the test names of nextest and Bazel on one commit
- [ ] Validate and wrap

## Decisions

- **The checks move by name, not by file.** The ruleset matches a check's name, so `bazel.yml` names its sum
  `Rust tests` and its lint `Rust lint`. Moving the jobs into `ci.yml` was the alternative: more to review, no gain.
- **The release build stays behind `Rust tests` on a pull request.** It is the slowest Bazel job, but a failure that
  only `-c opt` shows would otherwise turn `master` red.
- **The cargo capture of `tddy-tools analyze coverage` stays.** It serves users' cargo projects, as the restructure engine does.
- **macOS is unproven.** The Bazel build of `tddy-desktop` on macOS has not been run; the operator deferred that check
  on 2026-12-27, and it does not hold this change.
- **The musl build of `tddy-sandbox-runner` is deleted** (`packages/tddy-sandbox-runner/docker/musl-cross`, a script and
  its Dockerfile). It built only with cargo, nothing calls it, and it has been broken since #250: it takes `packages/`
  for the repository root. Porting it to Bazel was the alternative, for a binary nothing uses. The orchestrator approved it.
