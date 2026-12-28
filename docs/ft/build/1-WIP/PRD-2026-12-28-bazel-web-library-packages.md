# Type-check and unit-test every web package from its dependencies' declarations - PRD

**Date**: 2026-12-28
**PRD Type**: Technical Improvement
**Streak:** `#bazel-web` 2/7

## Affected Features

- **Primary Feature**: [Bazel build](../bazel.md)

## Summary

Every web package gets its Bazel targets. A package compiles against the declarations of the packages it uses, never their code. The check `Web lint` is back, as a Bazel build.

## Background

Only react-commons is on Bazel. No check type-checks the web code.

## Proposed Changes

- `BUILD.bazel` of the 16 other library packages, of `tddy-web` and of `tddy-storybook`
- the dependency rule in the targets: `:code` is visible to its own package and the two wiring packages; `:code_for_tests` is `testonly`, so Bazel refuses it to anything that ships
- `tools/web-dependencies/guard_test.py`, the guard over the whole build graph, like the one of flat-deps
- `:types_tests`, the type check of tests and specs, where it is clean today
- the job `Web lint` in `bazel-web.yml`; the old one leaves `web.yml`

**What stays the same**

- the type errors in the specs of the five excluded packages (each has its own backlog entry)
- Cypress runs
- splitting any package

## Requirements

1. Give `livekit-web` the type of `import.meta.env`
2. Move `terminalEngineAttachContract.ts` out of terminal-web's production sources
3. Declare what tests read outside their package: the boundary rule, `real-git.ts`, the builders
4. Write the guard over the edges Bazel reports (`genquery`, as `//:flat_dependency_rules` does); it fails when a non-test target of one web package reaches another's code instead of its `.d.ts` target
5. Name `tddy-web` and `tddy-storybook` as the only exceptions, in the guard itself; there is no allowlist
6. Carry `web-lint-exclusions.json` over as an attribute that names its backlog entry
7. Drop the 12 `packageBoundary.test.ts` only where the graph now says the same; keep the rest

## Acceptance Criteria

- [ ] every web package has Bazel targets
- [ ] a type-check exclusion names its backlog entry
- [ ] the list of exclusions only shrinks
- [ ] no package that ships depends on another package's code
- [ ] a test may depend on another package's code
- [ ] only tddy-web and tddy-storybook may bundle other packages' code
- [ ] a hand-written target that breaks the rule is found and named
- [ ] the guard has read every web package
- [ ] `Web lint` builds every `:types`
- [ ] every `:unit` passes

## Success

`Web lint` builds every declaration target; `Web tests` runs all unit suites. A change to a package's code that leaves its declarations alone re-checks no other package.
