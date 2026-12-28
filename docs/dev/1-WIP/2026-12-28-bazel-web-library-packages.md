# Changeset: Type-check and unit-test every web package from its dependencies' declarations

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — 18 packages, two source fixes, a rule enforced in the build graph
**Snapshot mode:** full
**Streak:** `#bazel-web` 2/7
**PR:** [#1522](https://github.com/uppin/tddy-coder/pull/1522), `build(web): type-check and unit-test every web package from its dependencies' declarations (#bazel-web 2/7)`

## Initial Discovery

[2026-12-28-bazel-web-library-packages-initial-discovery.md](./2026-12-28-bazel-web-library-packages-initial-discovery.md)

## Affected Packages

- **all web packages**

## Related Feature Documentation

- [PRD-2026-12-28-bazel-web-library-packages.md](../../ft/build/1-WIP/PRD-2026-12-28-bazel-web-library-packages.md)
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

Every web package gets its Bazel targets. A package compiles against the declarations of the packages it uses, never their code. The check `Web lint` is back, as a Bazel build.

## Background

Bazel builds all Rust since 2026-12-27. The operator asked for the web packages to follow, with Aspect's rules, so that Rust and web are one build. The web checks have been switched off since the same day.

## Responsibility

This PR owns:

- `BUILD.bazel` of the 16 other library packages, of `tddy-web` and of `tddy-storybook`
- the dependency rule in the targets: `:code` is visible to its own package and the two wiring packages; `:code_for_tests` is `testonly`, so Bazel refuses it to anything that ships
- `tools/web-dependencies/guard_test.py`, the guard over the whole build graph, like the one of flat-deps
- `:types_tests`, the type check of tests and specs, where it is clean today
- the job `Web lint` in `bazel-web.yml`; the old one leaves `web.yml`

## Boundaries

This PR does not touch:

- the type errors in the specs of the five excluded packages (each has its own backlog entry)
- Cypress runs
- splitting any package

## Placement

**Streak:** `#bazel-web` — n2 of 7
**Unit:** stack `npm-rules` — position 2 of 7 (n1 · **n2** · n3 · n4 · n5 · n6 · n7)
**Base:** `feature/bazel-web/npm-rules`
**Snapshot mode:** full — the PR changes Bazel files, which the web-only allowlist does not cover
**Why stacked:** it uses what n1 npm-rules (#1521) deliver

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| n1 npm-rules (#1521) | `tddy_web_package`, npm packages, the job `Web tests` | every package calls the macro (behaviour) | change the lockfile, the registry or the cache |

## Draft PR contract

The first push carries the surface under *Responsibility* and the failing tests under *Acceptance Tests*. The same PR then implements it; it must not merge in that state.

## Green wave

**Wave:** 2 of 5
**Greenable independently:** no — it needs n1 npm-rules (#1521) to deliver
**Concurrent with:** none
**Blocks:** n3 app-bundle, n4 component-tests, n5 rust-backed-tests, n6 storybook-bundle

The streak's dependency edges (all behaviour needs):

    n1 npm-rules (#1521) ⇒ n2, n3, n4
    n2 library-packages ⇒ n3, n4, n5, n6
    n3 app-bundle ⇒ n5, n6, n7
    n4 component-tests ⇒ n5, n7
    n5 rust-backed-tests ⇒ n7
    n6 storybook-bundle ⇒ n7

## Prerequisites

### ⚠ DURING — [2026-11-07-terminal-web-does-not-typecheck.md](../todo/2026-11-07-terminal-web-does-not-typecheck.md)

The production half becomes clean here; the 14 errors in tests stay excluded.

### ⚠ DURING — [2026-11-07-session-web-specs-do-not-typecheck.md](../todo/2026-11-07-session-web-specs-do-not-typecheck.md)

Specs stay excluded; production code is checked.

### ⚠ DURING — [2026-11-07-session-create-web-specs-do-not-typecheck.md](../todo/2026-11-07-session-create-web-specs-do-not-typecheck.md)

The same.

### ⚠ DURING — [2026-11-07-workspace-web-specs-do-not-typecheck.md](../todo/2026-11-07-workspace-web-specs-do-not-typecheck.md)

The same.

### ⚠ DURING — [2026-11-07-tddy-web-does-not-typecheck.md](../todo/2026-11-07-tddy-web-does-not-typecheck.md)

The same.

## Scope

- [x] Give `livekit-web` the type of `import.meta.env`
- [x] Move `terminalEngineAttachContract.ts` out of terminal-web's production sources
- [x] Declare what tests read outside their package: the boundary rule, `real-git.ts`, the builders
- [x] Write the guard over the edges Bazel reports (`genquery`, as `//:flat_dependency_rules` does); it fails when a non-test target of one web package reaches another's code instead of its `.d.ts` target
- [x] Name `tddy-web` and `tddy-storybook` as the only exceptions, in the guard itself; there is no allowlist
- [x] Carry `web-lint-exclusions.json` over as an attribute that names its backlog entry
- [x] Keep every `packageBoundary.test.ts`: the graph now says what they do (decision 7 keeps them all)
- [x] Every acceptance test passes
- [x] Guides and feature docs describe the new state

## Technical Changes

### State A (Current)

Only react-commons is on Bazel. No check type-checks the web code.

### State B (Target)

`Web lint` builds every declaration target; `Web tests` runs all unit suites. A change to a package's code that leaves its declarations alone re-checks no other package.

### Delta (What's Changing)

See *Responsibility*.

## Implementation Milestones

1. [x] Give `livekit-web` the type of `import.meta.env`
2. [x] Move `terminalEngineAttachContract.ts` out of terminal-web's production sources
3. [x] Declare what tests read outside their package: the boundary rule, `real-git.ts`, the builders
4. [x] Write the guard over the edges Bazel reports (`genquery`, as `//:flat_dependency_rules` does); it fails when a non-test target of one web package reaches another's code instead of its `.d.ts` target
5. [x] Name `tddy-web` and `tddy-storybook` as the only exceptions, in the guard itself; there is no allowlist
6. [x] Carry `web-lint-exclusions.json` over as an attribute that names its backlog entry
7. [x] Keep every `packageBoundary.test.ts` (decision 7 keeps them all)

## Testing Plan

**Test level:** data tests over the workflows, lists and generated files, and scripts run against stand-ins; the real builds run on the PR's own checks. Local runs are scoped to one package.

## Acceptance Tests

`scripts/bazel-web-packages.test.ts`

- [x] every web package has Bazel targets
- [x] a type-check exclusion names its backlog entry
- [x] the list of exclusions only shrinks

`tools/web-dependencies/guard_test.py`

- [x] no package that ships depends on another package's code
- [x] a test may depend on another package's code
- [x] only tddy-web and tddy-storybook may bundle other packages' code
- [x] a hand-written target that breaks the rule is found and named
- [x] the guard has read every web package

`Bazel`

- [x] `Web lint` builds every `:types`
- [x] every `:unit` passes

## Decisions & Trade-offs

- **The dependency rule is enforced twice.** The targets make Bazel refuse the build; the guard test reads the whole graph, so a target written by hand cannot get around it. The operator asked for the guard.
- **Types and unit tests in one PR.** Both need the same `BUILD.bazel` files, and the prototype showed the tests need little more than declared inputs.
