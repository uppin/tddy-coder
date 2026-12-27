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
- `scripts/cargo-lock.ts`, which refuses a lock file that lags the manifests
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

Closed here, their files deleted:

- `2026-12-26-drop-cargo-takes-over-the-coverage-harness`: by a decision, below.
- `2026-10-04-confirm-compile-timings-summary-on-ci`, `2026-10-04-split-e2e-leg-compile-by-test-target`: the jobs are gone.
- `2026-10-04-rust-e2e-leg-shared-livekit-and-deadline-waits`: its job, time limit and nextest group are gone. Of its small
  items, the divergence test waits for the report now, and the three fixed session ids name no LiveKit room.
- `2026-11-28-bazel9-feasibility`: answered by the operator's decision.
- `2026-08-15-echoes-a-message-over-sandbox-service…-is-skipped-in`: nextest's skip is gone, and the test passes in the shards.
- `2026-12-26-the-capability-tests-have-not-run-on-ci`, `2026-12-24-bazel-linux-sandbox-gaps`: every hermetic,
  `cgroups`, `host-tools` and `host-root` target passed on `master` at `89215ddf7` (run 52063332942).
- `2026-12-26-the-sharded-bazel-check-is-unmeasured`: the times of that run are in ci.md; the saved cache is 1.1 GB of its 4.

Narrowed:

- [drop cargo after every build is on Bazel](../todo/2026-12-26-drop-cargo-after-every-build-is-on-bazel.md): 16/16's half stays.
- [the Rust lint](../todo/2026-12-26-drop-cargo-takes-over-the-rust-lint.md): one gap of its guard stays.

## Acceptance tests

- [ ] `scripts/rust-tests-ci.test.ts`: the required checks are Bazel's, and nothing of the cargo checks is left
- [ ] `scripts/cargo-free.test.ts`: the guard finds a cargo build, and finds none in this repository
- [ ] `scripts/cargo-lock.test.ts`: `Cargo.lock` matches the manifests
- [ ] `scripts/bazel-policy-docs.test.ts`: the documents and the nix shell name one way to build

## TODO

- [x] Create changeset
- [x] Create failing acceptance tests
- [x] CI: the required checks on Bazel, the cargo jobs removed
- [x] The guard
- [x] The nix shell
- [x] AGENTS.md, guides, skills and commands
- [ ] Compare the test names of nextest and Bazel on one commit
- [ ] Validate and wrap

## Decisions

- **The checks move by name, not by file.** The ruleset matches a check's name, so `bazel.yml` names its sum
  `Rust tests` and its lint `Rust lint`. Moving the jobs into `ci.yml` was the alternative: more to review, no gain.
- **The release build stays behind `Rust tests` on a pull request.** It is the slowest Bazel job, but a failure that
  only `-c opt` shows would otherwise turn `master` red.
- **The cargo capture of `tddy-tools analyze coverage` stays.** It serves users' cargo projects, as the restructure engine does.
- **A lock file that lags the manifests is refused by a script.** Every cargo job passed `--locked`. Bazel resolves what
  the lock file is missing by itself and says nothing, so without a check two builds of one commit could differ. The
  script compares the manifests with the lock file; running cargo's resolver through Bazel was the alternative, and it
  takes minutes.
- **The rule against `CARGO_INCREMENTAL=0` (operator, 2026-12-05) leaves AGENTS.md** with the cargo builds it was about.
- **macOS is unproven.** The Bazel build of `tddy-desktop` on macOS has not been run; the operator deferred that check
  on 2026-12-27, and it does not hold this change.
- **The musl build of `tddy-sandbox-runner` is deleted** (`packages/tddy-sandbox-runner/docker/musl-cross`, a script and
  its Dockerfile). It built only with cargo, nothing calls it, and it has been broken since #250: it takes `packages/`
  for the repository root. Porting it to Bazel was the alternative, for a binary nothing uses. The orchestrator approved it.
