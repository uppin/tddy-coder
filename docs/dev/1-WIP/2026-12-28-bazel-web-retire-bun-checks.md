# Changeset: Bazel is the only thing that builds and tests the web packages

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 3 — deletions across workflows, scripts and docs
**Snapshot mode:** full
**Streak:** `#bazel-web` 7/7
**PR:** [#1528](https://github.com/uppin/tddy-coder/pull/1528), `ci(web): Bazel is the only thing that builds and tests the web packages (#bazel-web 7/7)`

## Initial Discovery

[2026-12-28-bazel-web-retire-bun-checks-initial-discovery.md](./2026-12-28-bazel-web-retire-bun-checks-initial-discovery.md)

## Affected Packages

- **all web packages**

## Related Feature Documentation

- [PRD-2026-12-28-bazel-web-retire-bun-checks.md](../../ft/build/1-WIP/PRD-2026-12-28-bazel-web-retire-bun-checks.md)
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
- [ ] `scripts/run-ci-script-checks.sh script-tests` and `generated-code` pass
- [ ] Measured runner cost and time in the PR's `## Decisions`
- [ ] Wrap documentation

## Summary

The switched-off workflows, their sharding and change-detection scripts and the packages' CI scripts are deleted. `bun install` stays for development.

## Background

Bazel builds all Rust since 2026-12-27. The operator asked for the web packages to follow, with Aspect's rules, so that Rust and web are one build. The web checks have been switched off since the same day.

## Responsibility

This PR owns:

- deleting what is left of `web.yml`, `scripts/web-ci.ts`, `scripts/web-affected.ts`, `web-lint-exclusions.json` and their tests
- the `*:ci` scripts and `tddyCi` in every `package.json`
- `AGENTS.md`, `ci.md`, `bazel.md`, `local-web-dev.md`: how to build and test web code

## Boundaries

This PR does not touch:

- `bun run` for the dev servers and for a single spec in a window
- making the new checks required: the operator decides

## Placement

**Streak:** `#bazel-web` — n7 of 7
**Unit:** stack `npm-rules` — position 7 of 7 (n1 · n2 · n3 · n4 · n5 · n6 · **n7**)
**Base:** `feature/bazel-web/storybook-bundle`
**Snapshot mode:** full — the PR changes Bazel files, which the web-only allowlist does not cover
**Why stacked:** it uses what n4 component-tests (#1525), n5 rust-backed-tests (#1526), n6 storybook-bundle (#1527), n3 app-bundle (#1524) deliver

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n4 component-tests (#1525) | the cluster | it replaces the old shards (behaviour) | change it |
| n5 rust-backed-tests (#1526) | the three suites | they replace the `needs` handling (behaviour) | change them |
| n6 storybook-bundle (#1527) | the Storybook target | it replaces `storybook.yml` (behaviour) | change it |
| n3 app-bundle (#1524) | the bundle target | it replaces `build:ci` (behaviour) | change it |

## Draft PR contract

The first push carries the surface under *Responsibility* and the failing tests under *Acceptance Tests*. The same PR then implements it; it must not merge in that state.

## Green wave

**Wave:** 5 of 5
**Greenable independently:** no — it needs n4 component-tests (#1525), n5 rust-backed-tests (#1526), n6 storybook-bundle (#1527), n3 app-bundle (#1524) to deliver
**Concurrent with:** none
**Blocks:** none

The streak's dependency edges (all behaviour needs):

    n1 npm-rules (#1521) ⇒ n2, n3, n4
    n2 library-packages (#1522) ⇒ n3, n4, n5, n6
    n3 app-bundle (#1524) ⇒ n5, n6, n7
    n4 component-tests (#1525) ⇒ n5, n7
    n5 rust-backed-tests (#1526) ⇒ n7
    n6 storybook-bundle (#1527) ⇒ n7

## Scope

- [ ] Prove each deleted check has a successor that ran green on master
- [ ] Find users of the deleted scripts outside CI
- [ ] Take `bun install` out of every job that no longer needs it
- [ ] Every acceptance test passes
- [ ] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

Two ways to build and test the web packages exist.

### State B (Target)

One.

### Delta (What's Changing)

See *Responsibility*.

## Implementation Milestones

1. [ ] Prove each deleted check has a successor that ran green on master
2. [ ] Find users of the deleted scripts outside CI
3. [ ] Take `bun install` out of every job that no longer needs it

## Testing Plan

**Test level:** data tests over the workflows, lists and generated files, and scripts run against stand-ins; the real builds run on the PR's own checks. Local runs are scoped to one package.

## Acceptance Tests

`scripts/web-is-on-bazel.test.ts`

- no workflow installs npm packages to build or test web code
- no script picks web packages by changed paths
- the guide names one command to test a web package

## Decisions & Trade-offs

- **bun install stays** for the Vite dev servers, whose reload depends on files in the checkout.
