# Changeset: Master CI builds and tests release binaries (#snapshot 2/4)

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — two workflows plus the shared gate, event-dependent profile across ~9 jobs, cache-ownership semantics (who writes which key), two small CI scripts with tests
**Work item**: n37
**Stack**: #snapshot 2/4 — branch `feature/snapshot/master-release-ci`, base `feature/snapshot/test-binaries-by-profile`

## Initial Discovery

[2026-12-04-snapshot-master-release-ci-initial-discovery.md](./2026-12-04-snapshot-master-release-ci-initial-discovery.md)

## Prerequisites

### ⚠ DURING — The shipped binary set is restated in eight places — [`2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md`](../todo/2026-09-16-the-shipped-binary-set-is-restated-in-eight-places-and-one-is-pinned.md)

The release set this node stages is read from `install`'s `INSTALLED_BINARIES` by
`scripts/stage-release-set.sh`, never restated. If green also routes `tddy-dist` staging through
it, the entry's `ci.yml` row closes — record that in the entry rather than deleting it (the
fixture rows stay open).

### ⚠ DURING — release changes the default data dir

`default_tddy_data_dir()` (`packages/tddy-session-store/src/output/writer.rs:107`) is
`tmp/.tddy` in debug and `$HOME/.tddy` in release. Any suite that relies on the default will touch
the runner's home under release. Fix such a suite to pass an explicit temp dir; never make the
product default depend on being under test.

## Responsibility

On a push to `master` (and a manual dispatch on `master`) every Rust build, Rust test run and the
web shards' Rust fixtures use the **release** profile, cold, with no release cargo cache; release
binaries for x86_64 and arm64 leave CI as 1-day artifacts named `tddy-release-<triple>`. A set of
check-less **cache-feed** jobs keeps writing the debug caches PRs restore. PR and branch runs are
unchanged.

## Boundaries

- **No packaging, no publishing, no portability fix-ups** (patchelf, smoke runs, tarballs, `.deb`,
  release notes, `snapshot.yml`) — node 3 (`feature/snapshot/publish`).
- **No change to required check names** or the ruleset.
- **No test-code changes beyond what release exposes** — the exec-site sweep is node 1's.
- **`rust-lint` unchanged** — clippy builds no binaries; its `lint` cache stays as is.
- **No macOS job.**

## Dependencies

| Parent node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #snapshot 1/4 `feature/snapshot/test-binaries-by-profile` | `tddy_workspace_bins::{workspace_bin, workspace_example, built_workspace_bin}` resolving `target/<profile of the test exe>`, `TDDY_WORKSPACE_BIN_DIR`, and every exec site + TS fixture converted | release test runs find release fixture binaries in `target/release/`; web shards set `TDDY_WORKSPACE_BIN_DIR` | add or change the helper, convert exec sites, or touch the pin test |

## Draft PR contract

1. **`scripts/ci-profile.sh`** — prints `profile=release` or `profile=debug` for `$EVENT` / `$REF`
   (release iff `REF == refs/heads/master` and `EVENT` is `push` or `workflow_dispatch`). Contract
   body: exits 1 "not implemented".
2. **`scripts/stage-release-set.sh <profile dir> <out dir>`** — copies exactly `INSTALLED_BINARIES`
   + `tddy-supervisor` (read from `./install`) from the profile dir into the out dir, `0755`; exits
   non-zero naming every missing binary. Contract body: exits 1 "not implemented".
3. **Failing tests**: `scripts/ci-profile.test.ts`, `scripts/stage-release-set.test.ts`,
   `scripts/master-release-ci.test.ts` (workflow structure, parsed with `Bun.YAML`), all three added
   to `Generated code` → "CI script tests".

Artifact names node 3 consumes: **`tddy-release-x86_64-unknown-linux-gnu`**,
**`tddy-release-aarch64-unknown-linux-gnu`** — flat directories holding the staged release set.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** partly — the three script tests need nothing from node 1, but the
change is only proven by master's own release run, whose test shards need node 1's exec-site sweep.
Green after node 1's green.
**Concurrent with:** #snapshot 3/4 (its tests are pure; it consumes only the artifact names above).
**Blocks:** #snapshot 3/4's packaging jobs at run time (they download `tddy-release-<triple>`).

    n1 → n2 → n3 → n4

```mermaid
graph TD
  G["gate (build-gate.yml)\noutputs: build, profile"] --> RB["Rust build\nrelease: --release, no cache\nuploads tddy-release-x86_64…"]
  G --> RA["Rust build (arm64)\nrelease: --release, no cache\nuploads tddy-release-aarch64…"]
  G --> TS["Rust tests shards\n--cargo-profile release, fixtures in target/release"]
  G --> E2["Rust e2e archive + shards\n--cargo-profile release"]
  G --> WS["Web tests shards\ntddy-coder/echo_server --release\nTDDY_WORKSPACE_BIN_DIR=target/release"]
  G --> CF["Cache feed jobs (release runs only)\ndebug build / build-arm64 / test-shard-i\nsave caches, no tests"]
  SR["scripts/stage-release-set.sh"] -->|reads| I["install: INSTALLED_BINARIES"]
  RB --> SR
  RA --> SR
```

Must-not edges:

- [ ] No `Swatinem/rust-cache` step runs in a release-profile job other than the cache-feed jobs.
- [ ] No cache-feed job runs on a PR or a non-master ref.
- [ ] No job named like a required check is added or renamed.
- [ ] The release set is never listed in a workflow — only `stage-release-set.sh` names it, via `install`.

## Affected Packages

None (no crate changes). Repository CI: `.github/workflows/{build-gate,ci,web}.yml`,
`scripts/ci-profile.sh`, `scripts/stage-release-set.sh` and their tests,
`docs/dev/guides/ci.md` (§ Caching, § Rust tests, § Where the deployed binaries come from, new
§ Master builds release).

## Related Feature Documentation

- PRD: `docs/ft/build/1-WIP/PRD-2026-12-04-master-snapshot-release.md` (on `feature/snapshot/test-binaries-by-profile`).
- [ci.md](../guides/ci.md).

## Summary

Master stops building debug for anything it checks. Its build, its tests and the web tests'
backend are release binaries, so a green master means "the release build works", and the binaries
node 3 ships are the ones that were tested.

## Background

Operator decisions (2026-12-04): "master should only build release binaries … release build + tests
against release build and web build + tests against the release backend"; "for release we only
need final dist binaries. No intermediate deps, incremental etc." — release keeps no cargo cache;
PR caches stay warm through a debug cache-feed.

## Scope

- [x] `build-gate.yml` outputs `profile` (from `scripts/ci-profile.sh`).
- [x] `rust-build`: release → `cargo build --release --workspace --bins --examples --locked`, no
      rust-cache; `rust-fixture-bins` and `tddy-dist` staged from `target/release`; uploads
      `tddy-release-x86_64-unknown-linux-gnu` via `stage-release-set.sh`.
- [x] `rust-build-arm64`: same on arm64, uploads `tddy-release-aarch64-unknown-linux-gnu`.
- [x] `rust-test-build`, `rust-test-shard`, `rust-e2e-shard`, `rust-livekit-e2e`: release →
      `--cargo-profile release`, fixtures into `target/release/`, no rust-cache restore/save.
- [x] `web.yml` shards: release → `--release` fixtures, `TDDY_WORKSPACE_BIN_DIR=$PWD/target/release`.
- [x] Cache-feed jobs (release runs only): `Cache feed (build)`, `Cache feed (build arm64)`,
      `Cache feed (test shard i/3)` — debug compile only (`nextest-windowed … -- --no-run`), saving
      the same keys PRs restore today.
- [ ] Suites that break only under release fixed (expected: the data-dir default, timing) —
      the direct `default_tddy_data_dir` test usages are profile-aware already; the first master
      release run is the designated detector for the indirect ones.
- [x] `ci.md` updated.

## Technical Changes

### State A (Current)

See discovery. Every job compiles debug; master writes the `build`, `build-arm64`, `test-shard-i`,
`lint` caches and the nix cache; PRs restore them.

### State B (Target)

| Run | Profile | Who writes `build` / `build-arm64` / `test-shard-i` |
|---|---|---|
| PR, `#forcebuild` dispatch on a branch | debug, cached (unchanged) | nobody (unchanged) |
| push / dispatch on `master` | release, uncached | the cache-feed jobs (debug) |

Jobs read `needs.gate.outputs.profile` (`debug` | `release`, also the `target/` subdirectory name);
the cargo flag is derived from it in the step.

### Delta

| File | Change |
|---|---|
| `build-gate.yml` | checkout + `scripts/ci-profile.sh`; output `profile` |
| `ci.yml` | profile-aware steps in 7 jobs; 3 cache-feed jobs; release-set uploads |
| `web.yml` | profile-aware fixture builds + env |
| `scripts/ci-profile.sh`, `scripts/stage-release-set.sh` | new, with tests |
| `docs/dev/guides/ci.md` | master profile, cache ownership, artifacts |

## Implementation Milestones

- [x] Script contracts + failing tests pushed
- [x] Scripts implemented; their tests green
- [ ] Workflows changed; structure test green; PR CI (debug) still green
- [ ] First master release run inspected (times, disk, failures) — after merge, by the operator

## Testing Plan

### Testing Strategy

- **Script tests** (bun, executed for real): `ci-profile.sh` over the event/ref table;
  `stage-release-set.sh` against a temp profile dir and a temp copy of an `install` with a known
  `INSTALLED_BINARIES`.
- **Workflow structure** (bun + `Bun.YAML`): asserts the properties in the must-not list and the
  artifact names, not step-by-step text, so green keeps freedom over step shape.
- **The real proof** is master's own run after merge; this PR's CI (debug) proves PR runs did not
  change.

### Testing Options Analysis

| Option | Verdict |
|---|---|
| `actionlint` | not now — a new dependency (operator approval needed); YAML parse + structural asserts cover what we pin |
| `workflow_dispatch` of this branch with profile forced to release | possible during green to rehearse; not a committed test (it would run a full cold release on demand) |

## Acceptance Tests

`scripts/ci-profile.test.ts`:
- `a push to master builds release`
- `a manual dispatch on master builds release`
- `a pull request builds debug`
- `a #forcebuild dispatch on a PR branch builds debug`
- `a push to any other branch builds debug`

`scripts/stage-release-set.test.ts`:
- `stages exactly the binaries install ships, plus the supervisor`
- `stages them executable`
- `fails naming every binary the profile directory lacks`
- `ignores binaries install does not ship`

`scripts/master-release-ci.test.ts`:
- `the build gate exposes the profile it decided`
- `every job that compiles Rust reads the gate's profile`
- `no release-profile job restores or saves a cargo cache except the cache feed`
- `the cache feed runs only on release runs and writes the keys pull requests restore`
- `both architectures upload their release set for one day under the names the publisher reads`
- `release test runs take their fixture binaries from target/release`
- `the web shards build their Rust fixtures in the gate's profile and point the tests at them`
- `the new CI scripts' tests run in the Generated code check`

## Technical Debt & Production Readiness

## Decisions & Trade-offs

- **The profile is decided once, by the gate.** One output both workflows already wait for; no job
  re-derives "is this master".
- **Dispatch on master counts as master.** A manual re-run of master should prove the same thing a
  push does; `#forcebuild` dispatches run on PR branches and stay debug.
- **Cache-feed jobs carry no check.** They exist to save caches; a failure there is visible in the
  run but blocks nothing (not in the ruleset).
- **Master compute roughly doubles to triples** (cold release workspace + release test targets +
  debug feed). Minutes are free on this public repo; wall-clock is the release test compile.
- **Release `tddy-dist`** — the VM chain leg installs release binaries on master as a side effect,
  closing the "nothing proves the shipped artifact installs" gap `ci.md` names.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)

- Red run (2026-12-04): `bun test scripts/{ci-profile,stage-release-set,master-release-ci}.test.ts`
  — 16 fail (both scripts exit 1 "not implemented"; every workflow property is absent), 1 passes
  (the three tests are already listed in "CI script tests" by the contract commit).
### From @red (TDD Red Phase)
### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### Change Validation (@validate-changes)
### Test Validation (@validate-tests)
### Production Readiness (@prod-ready)
### Code Quality (@analyze-clean-code)

## TODO

- [x] Record initial discovery (`2026-12-04-snapshot-master-release-ci-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation (stack PRD, node 1)
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (approved 2026-12-04)
- [x] TDD Red — write failing unit/integration tests (in the contract commit)
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the CI script tests (`./dev bun test ./scripts/<name>.test.ts` per touched script) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
