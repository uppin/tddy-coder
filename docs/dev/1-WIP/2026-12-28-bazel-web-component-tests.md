# Changeset: Run the Cypress component tests with Bazel in the web workflow

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — about 450 spec files, browser and Vite in a sandbox, a sharded job with caches
**Snapshot mode:** full
**Streak:** `#bazel-web` 4/7
**PR:** [#1525](https://github.com/uppin/tddy-coder/pull/1525), `test(web): run the Cypress component tests with Bazel in the web workflow (#bazel-web 4/7)`

## Initial Discovery

[2026-12-28-bazel-web-component-tests-initial-discovery.md](./2026-12-28-bazel-web-component-tests-initial-discovery.md)

## Affected Packages

- **12 packages with component specs**

## Related Feature Documentation

- [PRD-2026-12-28-bazel-web-component-tests.md](../../ft/build/1-WIP/PRD-2026-12-28-bazel-web-component-tests.md)
- [build/bazel.md](../../ft/build/bazel.md)

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — write failing unit/integration tests
- [ ] Implement production code making tests pass
- [x] `scripts/run-ci-script-checks.sh script-tests` and `generated-code` pass
- [ ] Measured runner cost and time in the PR's `## Decisions`
- [ ] Wrap documentation

## Summary

Every Cypress component suite is a Bazel test. `Web tests` becomes a cluster of shards that reuse results: an unchanged package's specs do not run again.

## Background

Bazel builds all Rust since 2026-12-27. The operator asked for the web packages to follow, with Aspect's rules, so that Rust and web are one build. The web checks have been switched off since the same day.

## Responsibility

This PR owns:

- `aspect_rules_cypress` 0.8.0 and Cypress 14.5.4 by checksum
- `tddy_component_tests` in `bazel/web.bzl`, one target per package, split into groups
- component tests of the packages that need no Rust binary
- the shards of `Web tests`, in the web workflow of npm-rules and under its job cap; the old job leaves `web.yml`

## Boundaries

This PR does not touch:

- livekit-rpc-web's specs (rust-backed-tests)
- Storybook and end-to-end specs, which no check runs today
- spec content, beyond what a sandbox needs

## Placement

**Streak:** `#bazel-web` — n4 of 7
**Unit:** stack `npm-rules` — position 4 of 7 (n1 · n2 · n3 · **n4** · n5 · n6 · n7)
**Base:** `feature/bazel-web/app-bundle`
**Snapshot mode:** full — the PR changes Bazel files, which the web-only allowlist does not cover
**Why stacked:** it uses what n1 npm-rules (#1521), n2 library-packages (#1522) deliver

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 npm-rules (#1521) | npm packages, the results cache | Cypress and Vite come from it (behaviour) | change the lockfile's format |
| n2 library-packages (#1522) | `:code` of every package | specs mount it (behaviour) | change a package's targets |

## Draft PR contract

The first push carries the surface under *Responsibility* and the failing tests under *Acceptance Tests*. The same PR then implements it; it must not merge in that state.

## Green wave

**Wave:** 3 of 5
**Greenable independently:** no — it needs n1 npm-rules (#1521), n2 library-packages (#1522) to deliver
**Concurrent with:** n3 app-bundle (#1524)
**Blocks:** n5 rust-backed-tests, n7 retire-bun-checks

The streak's dependency edges (all behaviour needs):

    n1 npm-rules (#1521) ⇒ n2, n3, n4
    n2 library-packages (#1522) ⇒ n3, n4, n5, n6
    n3 app-bundle (#1524) ⇒ n5, n6, n7
    n4 component-tests ⇒ n5, n7
    n5 rust-backed-tests ⇒ n7
    n6 storybook-bundle ⇒ n7

## Prerequisites

### ⚠ DURING — [2026-12-04-cypress-configs-not-typechecked.md](../todo/2026-12-04-cypress-configs-not-typechecked.md)

The configs become inputs of a target; type-check them there if they are clean, else narrow the entry.

### ⚠ DURING — [2026-10-23-cypress-runs-without-the-react-compiler.md](../todo/2026-10-23-cypress-runs-without-the-react-compiler.md)

Unchanged: the specs keep running without the compiler.

## Scope

- [x] Find out whether a package can use 14.5.4 (the version in the lock) with the checksums given by hand; the rules list up to 14.5.2
- [ ] Give each run its own profile folder and port; no network
- [x] Share the two drivers session-web takes from terminal-web as a test-only target
- [x] Choose group size by measurement: a run pays Vite and Electron once per group
- [ ] Deal groups to shards by the time they took last
- [ ] Count results: the number of tests must equal what `web.yml` ran
- [ ] Every acceptance test passes
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

About 450 component specs exist and no check runs them.

### State B (Target)

They run on every PR that reaches them, with the caching rules of the Rust tests.

### Delta (What's Changing)

See *Responsibility*.

## Implementation Milestones

1. [x] Find out whether a package can use 14.5.4 (the version in the lock) with the checksums given by hand; the rules list up to 14.5.2
2. [ ] Give each run its own profile folder and port; no network
3. [x] Share the two drivers session-web takes from terminal-web as a test-only target
4. [x] Choose group size by measurement: a run pays Vite and Electron once per group
5. [ ] Deal groups to shards by the time they took last
6. [ ] Count results: the number of tests must equal what `web.yml` ran

## Testing Plan

**Test level:** data tests over the workflows, lists and generated files, and scripts run against stand-ins; the real builds run on the PR's own checks. Local runs are scoped to one package.

## Acceptance Tests

`scripts/bazel-web-cluster.test.ts`

- every component spec belongs to exactly one test target
- a spec that needs a Rust binary is not in the plain cluster
- web shards run in the web workflow
- a shard reuses master's results and its own earlier ones
- a failed shard still saves the results it has

`Bazel`

- every component suite passes 20 runs in a row

## Measurements

On a shared 16-core host with a load of 30 to 40.

Group size, the 25 specs of tddy-hosts-web, one group at a time:

| Specs in a group | Groups | All groups | Longest group |
|---|---|---|---|
| 5 | 5 | 284 s | 58 s |
| 10 | 3 | 261 s | 114 s |
| 25 | 1 | 212 s | 210 s |

Ten is kept: a cold run and the rerun for one changed spec are about as cheap with five, within the noise.

Four groups of tddy-workspace-web on four cores: 325 s two at a time, 236 s four at a time.

## Decisions & Trade-offs

- **One target per package, in groups,** not one per spec: 450 starts of Vite and Electron cost more than they save.
- **Flaky is red:** a suite that fails one run in 20 is fixed here, not retried.
