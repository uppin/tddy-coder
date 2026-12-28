# Changeset: Bazel builds the static Storybook

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 3 — one package, one bundler, one job
**Snapshot mode:** full
**Streak:** `#bazel-web` 6/7
**PR:** [#1527](https://github.com/uppin/tddy-coder/pull/1527), `build(web): Bazel builds the static Storybook (#bazel-web 6/7)`

## Initial Discovery

[2026-12-28-bazel-web-storybook-bundle-initial-discovery.md](./2026-12-28-bazel-web-storybook-bundle-initial-discovery.md)

## Affected Packages

- **tddy-storybook**

## Related Feature Documentation

- [PRD-2026-12-28-bazel-web-storybook-bundle.md](../../ft/build/1-WIP/PRD-2026-12-28-bazel-web-storybook-bundle.md)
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
- [x] `scripts/run-ci-script-checks.sh script-tests` and `generated-code` pass
- [ ] Measured runner cost and time in the PR's `## Decisions`
- [ ] Wrap documentation

## Summary

`//packages/tddy-storybook:static` builds the Storybook from the packages' code. `Storybook build` runs as part of `Web build`.

## Background

Bazel builds all Rust since 2026-12-27. The operator asked for the web packages to follow, with Aspect's rules, so that Rust and web are one build. The web checks have been switched off since the same day.

## Responsibility

This PR owns:

- `//packages/tddy-storybook:static` and its story inputs
- `storybook.yml` goes away; its job becomes a target of `Web build`

## Boundaries

This PR does not touch:

- Storybook end-to-end specs: no check runs them today, and a backlog entry will say what they need
- the dev server `bun run storybook`

## Placement

**Streak:** `#bazel-web` — n6 of 7
**Unit:** stack `npm-rules` — position 6 of 7 (n1 · n2 · n3 · n4 · n5 · **n6** · n7)
**Base:** `feature/bazel-web/rust-backed-tests`
**Snapshot mode:** full — the PR changes Bazel files, which the web-only allowlist does not cover
**Why stacked:** it uses what n3 app-bundle (#1524), n2 library-packages (#1522) deliver

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n3 app-bundle (#1524) | `tddy_web_bundle`, the job `Web build` | the same action shape, with Storybook's builder (behaviour) | change the app's bundle |
| n2 library-packages (#1522) | `:code` and the stories of every package | the bundle is made from them (behaviour) | move a story |

## Draft PR contract

The first push carries the surface under *Responsibility* and the failing tests under *Acceptance Tests*. The same PR then implements it; it must not merge in that state.

## Green wave

**Wave:** 4 of 5
**Greenable independently:** no — it needs n3 app-bundle (#1524), n2 library-packages (#1522) to deliver
**Concurrent with:** n5 rust-backed-tests (#1526)
**Blocks:** n7 retire-bun-checks

The streak's dependency edges (all behaviour needs):

    n1 npm-rules (#1521) ⇒ n2, n3, n4
    n2 library-packages (#1522) ⇒ n3, n4, n5, n6
    n3 app-bundle (#1524) ⇒ n5, n6, n7
    n4 component-tests (#1525) ⇒ n5, n7
    n5 rust-backed-tests (#1526) ⇒ n7
    n6 storybook-bundle ⇒ n7

## Scope

- [x] Declare stories as inputs of the wiring package only
- [x] Turn Storybook's own usage reporting off in the action
- [x] Check that every story file is in the bundle's index
- [x] Every acceptance test passes
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

`storybook.yml` is switched off; a broken story is found by hand.

### State B (Target)

A story that does not build fails `Web build`.

### Delta (What's Changing)

See *Responsibility*.

## Implementation Milestones

1. [x] Declare stories as inputs of the wiring package only
2. [x] Turn Storybook's own usage reporting off in the action
3. [x] Check that every story file is in the bundle's index

## Testing Plan

**Test level:** data tests over the workflows, lists and generated files, and scripts run against stand-ins; the real builds run on the PR's own checks. Local runs are scoped to one package.

## Acceptance Tests

`scripts/storybook-bundle.test.ts`

- every story file is in the static Storybook
- building it reports nothing to the vendor
- a story change rebuilds only the Storybook

## Decisions & Trade-offs

- **No check of its own:** one job builds both bundles, which costs one runner.
- **Storybook's own `build` command**, run by a driver beside the Vite one: its builder is not Vite alone.
- **`project.json` is deleted from the output:** it holds the time of the run; the site does not read it.
- **A preload makes Storybook's manager imports relative**, rather than leave the manager unminified.

## At wrap

`packages/tddy-storybook/docs/README.md` names `storybook.yml`; the Storybook is built by `Web build`.
