# Changeset: The web tests that start Rust programs take them from the same Bazel build

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — LiveKit, two Rust binaries, a flaky start to explain
**Snapshot mode:** full
**Streak:** `#bazel-web` 5/7
**PR:** [#1526](https://github.com/uppin/tddy-coder/pull/1526), `test(web): the web tests that start Rust programs take them from the same Bazel build (#bazel-web 5/7)`

## Initial Discovery

[2026-12-28-bazel-web-rust-backed-tests-initial-discovery.md](./2026-12-28-bazel-web-rust-backed-tests-initial-discovery.md)

## Affected Packages

- **tddy-livekit-rpc-web**
- **tddy-rust-typescript-tests**

## Related Feature Documentation

- [PRD-2026-12-28-bazel-web-rust-backed-tests.md](../../ft/build/1-WIP/PRD-2026-12-28-bazel-web-rust-backed-tests.md)
- [build/bazel.md](../../ft/build/bazel.md)

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [x] Implement production code making tests pass
- [ ] `scripts/run-ci-script-checks.sh script-tests` and `generated-code` pass
- [ ] Measured runner cost and time in the PR's `## Decisions`
- [ ] Wrap documentation

## Summary

livekit-rpc-web's specs and `tddy-rust-typescript-tests` depend on `echo_server`, `tddy-coder` and the bundle as Bazel targets. A Rust change that reaches them runs them.

## Background

Bazel builds all Rust since 2026-12-27. The operator asked for the web packages to follow, with Aspect's rules, so that Rust and web are one build. The web checks have been switched off since the same day.

## Responsibility

This PR owns:

- the test targets of livekit-rpc-web's specs and of `tddy-rust-typescript-tests`
- their programs as inputs, instead of `TDDY_WORKSPACE_BIN_DIR`
- LiveKit from the pinned image, started by `scripts/bazel-livekit.sh`
- `@types/bun` for `tddy-rust-typescript-tests` (already in the lock)

## Boundaries

This PR does not touch:

- the programs
- the e2e rigs of `E2E tests`
- LiveKit product behaviour

## Placement

**Streak:** `#bazel-web` — n5 of 7
**Unit:** stack `npm-rules` — position 5 of 7 (n1 · n2 · n3 · n4 · **n5** · n6 · n7)
**Base:** `feature/bazel-web/component-tests`
**Snapshot mode:** full — the PR changes Bazel files, which the web-only allowlist does not cover
**Why stacked:** it uses what n4 component-tests (#1525), n3 app-bundle (#1524), n2 library-packages (#1522) deliver

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n4 component-tests (#1525) | `tddy_component_tests` | livekit-rpc-web's specs use it (behaviour) | change the macro's defaults |
| n3 app-bundle (#1524) | `//packages/tddy-web:dist` | `tddy-coder` serves it in the test (behaviour) | build the bundle another way |
| n2 library-packages (#1522) | `:code` of the packages | the specs mount it (behaviour) | change a package's targets |

## Draft PR contract

The first push carries the surface under *Responsibility* and the failing tests under *Acceptance Tests*. The same PR then implements it; it must not merge in that state.

## Green wave

**Wave:** 4 of 5
**Greenable independently:** no — it needs n4 component-tests (#1525), n3 app-bundle (#1524), n2 library-packages (#1522) to deliver
**Concurrent with:** n6 storybook-bundle
**Blocks:** n7 retire-bun-checks

The streak's dependency edges (all behaviour needs):

    n1 npm-rules (#1521) ⇒ n2, n3, n4
    n2 library-packages (#1522) ⇒ n3, n4, n5, n6
    n3 app-bundle (#1524) ⇒ n5, n6, n7
    n4 component-tests (#1525) ⇒ n5, n7
    n5 rust-backed-tests ⇒ n7
    n6 storybook-bundle ⇒ n7

## Prerequisites

### ✅ RESOLVED HERE — [2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md](../todo/2026-11-07-web-checks-ignore-the-rust-binaries-they-exec.md)

The programs are declared inputs.

### ✅ RESOLVED HERE — [2026-10-18-web-tests-start-livekit-from-the-floating-master-image.md](../todo/2026-10-18-web-tests-start-livekit-from-the-floating-master-image.md)

The pinned image is used.

### ✅ RESOLVED HERE — [2026-11-07-rust-typescript-tests-does-not-typecheck.md](../todo/2026-11-07-rust-typescript-tests-does-not-typecheck.md)

Bun's types are installed.

### ⚠ DURING — [2026-10-18-livekit-web-start-echo-server-intermittently-exceeds-its-task-timeout.md](../todo/2026-10-18-livekit-web-start-echo-server-intermittently-exceeds-its-task-timeout.md)

These specs run again; the cause must be known before they may gate a PR.

## Scope

- [x] Decide where they run: they need Rust results, so they read the Rust cache and never compile Rust themselves
- [x] Pin LiveKit by reading `.config/livekit-server.image`
- [ ] Explain the 60 s start timeout with 20 runs; fix it or narrow the entry
- [x] Take the exclusion out of the type check
- [ ] Every acceptance test passes
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

The three suites run nowhere, and a Rust change could never trigger them.

### State B (Target)

They run when either side changes.

### Delta (What's Changing)

See *Responsibility*.

## Implementation Milestones

1. [x] Decide where they run: they need Rust results, so they read the Rust cache and never compile Rust themselves
2. [x] Pin LiveKit by reading `.config/livekit-server.image`
3. [ ] Explain the 60 s start timeout with 20 runs; fix it or narrow the entry
4. [x] Take the exclusion out of the type check

## Testing Plan

**Test level:** data tests over the workflows, lists and generated files, and scripts run against stand-ins; the real builds run on the PR's own checks. Local runs are scoped to one package.

## Acceptance Tests

`scripts/rust-backed-web-tests.test.ts`

- a change to echo_server runs the LiveKit web specs
- a change to tddy-coder runs the TypeScript contract tests
- the LiveKit server is the pinned one
- the job compiles no Rust

## Decisions & Trade-offs

- **No new Rust build.** If the results are missing, the job says so; it does not compile.
- **The job is in `release-e2e.yml`, beside `e2e`, not in `bazel-web.yml`.** The `build` job of the same run keeps
  `tddy-coder` and `echo_server` (`-c opt`), while the Rust checks keep only libraries, so a job in the web workflow
  would link Rust itself or depend on the timing of master's run. `scripts/release-scope.ts` answers `web_rust`, and
  builds the release binaries when it is true. The result is the check `Web tests with Rust programs`, not required.
- **"Compiles no Rust" is decided per action.** `scripts/bazel-prebuilt.sh` reads Bazel's execution log: a program that
  ran and is not a cache hit fails unless its mnemonic is one of the web ones `scripts/bazel-web-rust.sh` lists. An
  unknown mnemonic fails. `E2E tests` uses the same script and allows none.
- **The web guard is unchanged.** `:unit` is a test, which the guard lets use the bundle.
- **A run takes its own room and identities**, so the harnesses take the server's identity as a property.
- **`web.yml` holds no suite of its own.** Its job stays, switched off, with the variables the two suites read;
  #1528 deletes the workflow.
- **The start timeout is not explained.** 20 runs, 2 at a time, passed with the task at 207 ms at most; the entry is
  narrowed.
