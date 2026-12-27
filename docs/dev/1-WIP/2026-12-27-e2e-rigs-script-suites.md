# Changeset: Give the script and VM suites packages without the production graph

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 2 — moves of existing suites into two lean packages, no logic change
**Snapshot mode:** full
**PR**: [#1452](https://github.com/uppin/tddy-coder/pull/1452)
**PR title**: `refactor(e2e): give the script and VM suites packages without the production graph (#e2e-rigs 2/6)`

## Initial Discovery

[2026-12-27-e2e-rigs-script-suites-initial-discovery.md](./2026-12-27-e2e-rigs-script-suites-initial-discovery.md)

## Summary

The nine script suites link 90 workspace libraries to read shell scripts. After this change: they link no workspace library that implements anything.

## Responsibility

- `packages/tddy-e2e/scripts` (`tddy-e2e-scripts`, class `wiring_tests_only` with no workspace edge at all; n6 gives it the class `e2e_rig`, which n1 brings): `dev_script_contract`, `install_contract`, `web_dev_contract`, `path_without_relative_entries` and the nine suites that read or run repository scripts.
- `packages/tddy-e2e/install-config` (integration test, class `wiring_tests_only`): `install_supervisor`, which checks the installed files with the supervisor's own parser. It keeps its two production edges, `tddy-supervisor` and `tddy-daemon-kernel`, and no others.
- `packages/tddy-e2e/vm` (integration tests, class `wiring_tests_only`): the three guest-booting suites on `tddy-vm-testkit`, still non-hermetic `qemu` targets.

## Boundaries

- What the suites assert. This is a move: every test keeps its name and body, apart from the crate path in its `use` lines and one more `..` to the repository root.
- `tddy-supervisor --check-config` or any other new product surface for `install_supervisor`.

## Placement

**Streak:** `#e2e-rigs` — n2 of 6
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** it consumes nothing of the other nodes and nothing consumes it

## Dependencies

None.

## Draft PR contract

The first push of this PR, not its deliverable: the three packages with the moved suites. The baseline is green before and after; nothing is red.

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes
**Concurrent with:** n1, n3
**Blocks:** nothing

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n4 ⇒ n5 ⇒ n6      (n2, n3: standalone)

## Prerequisites

### ⚠ DURING — the shipped binary set is restated in eight places — [`2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md`](../todo/2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md)

Three of the eight places move to new paths. Recorded, not fixed here: the wrap corrects the paths in the entry.

## Technical Changes

### State A (Current)

The nine script suites link 90 workspace libraries to read shell scripts.

### State B (Target)

They link no workspace library that implements anything.

## Acceptance Tests

- The moved suites, same names, same count: the changeset records the count before and after.
- `scripts/bazel-vm-tests.test.ts` — the VM target labels at their new path.

## Scope

- [x] **Implementation**: the responsibilities above
- [x] **Testing**: every suite named above passes; 181 tests before the move, 181 after. The VM targets build, no guest was booted
- [ ] **Measured**: workspace libraries each moved suite links, and the minutes to rebuild and relink after a change in `tddy-core`, before and after
- [ ] **Package Documentation**: `docs/dev/guides/testing.md` and the package's `README.md`

## Decisions & Trade-offs

_Recorded in the PR under `## Decisions`._

## TODO

- [x] Record initial discovery (`2026-12-27-e2e-rigs-script-suites-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] PRD: none — test and build structure only, no product requirement changes
- [x] Create changeset (this document)
- [x] Failing acceptance tests: none, a move has no red phase; the suites pass before and after
- [x] Run the moved suites
- [x] Decision recorded — acceptance tests self-reviewed against this changeset
- [x] TDD Red — not applicable
- [x] TDD Green — the move
- [x] Run the touched packages' tests — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Validate tests (/validate-tests)
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Analyze code quality (/analyze-clean-code)
- [x] Linting and formatting
- [ ] Decision recorded — scope developed, every gap decided: ready to wrap
