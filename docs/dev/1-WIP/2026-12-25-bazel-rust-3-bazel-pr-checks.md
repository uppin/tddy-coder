# Changeset: Bazel for the Rust crates, streak 3 — a Bazel PR check over the affected targets and their dependents

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Feature (CI / build infrastructure)
**Complexity**: 3 — a pure selection function with a Bazel-graph parser, one new workflow on a macOS runner, a policy reversal across four documents
**Snapshot mode:** full
**PR**: [#1362](https://github.com/uppin/tddy-coder/pull/1362) · **Branch**: `feature/bazel-rust-3/bazel-pr-checks` · **Title**: `ci(bazel): build and test the affected Bazel targets and their dependents on PRs (#bazel-rust-3 11/12)`
**PRD**: [2026-12-25-bazel-rust-3-bazel-pr-checks-prd.md](./2026-12-25-bazel-rust-3-bazel-pr-checks-prd.md)

## Initial Discovery

[initial-discovery.md](./2026-12-25-bazel-rust-3-bazel-pr-checks-initial-discovery.md) — the CI shape, the Bazel
layer and the GitHub cache limits this plan rests on.

## Prerequisites

Step 2b verdicts (`docs/dev/todo/` and `packages/*/docs/code-issues/`):

- **Policy reversal, operator decision 2026-12-25.** `AGENTS.md` (Toolchain), `docs/dev/guides/bazel.md` and the
  `migration-to-bazel` skill's rules say Bazel runs on developer hosts only with no CI job. The operator's request
  reverses that; this node changes all of them. cargo stays the build of record (orchestrator brief).
- [`2026-11-28-bazel9-feasibility.md`](../todo/2026-11-28-bazel9-feasibility.md) — **ℹ Answered in part**: its §CI
  questions (would Bazel's CI pay off) get their first measurement from this check; the file stays as history.
- [`2026-11-02-ci-runs-no-linux-jail.md`](../todo/2026-11-02-ci-runs-no-linux-jail.md) — **— Unrelated**: cargo's
  Ubuntu jail suites; this check runs on macOS and runs no `cgroups` test.
- `2026-12-22-bazel-tests-tddy-*.md` (28 files) — **⚠ During**: each names tests that are `excluded` from Bazel. They
  are not Bazel targets, so the check cannot select them; nothing here may re-include one.
- **#1357** (`feature/bazel-rust-3/flat-dependencies-policy`, draft, lands before wave 3) — **⚠ During**: adds `:api`
  subpackages (`packages/<crate>/api/BUILD.bazel`) and `//tools/flat-dependencies`. Package resolution here is "the
  nearest directory with a `BUILD.bazel` that the query reports as a package", so a subpackage is its own package
  with no special case. The tauri-desktop acceptance list already names `//tools/flat-dependencies:*`.
- **#1355** (`feature/bazel-seatbelt-nonhermetic`, draft) — **⚠ During**: adds a new non-hermetic tag. The selection
  emits a `nonhermetic`-tagged test as build-only with whatever capability tag it carries, so a new tag needs no
  change here.
- **#1358, #1359** (flat-deps edge cuts), **#1360, #1361** (agent permissions, Muse hooks) — **— Unrelated**: no file
  this node edits.
- **Code issues:** this node adds `scripts/` and workflow files only; `scripts/` has no `docs/code-issues/`. No claimed
  issue touches `.github/workflows/` or `scripts/bazel-acceptance.sh`.

## Affected packages

None of the Rust or web packages. `scripts/`, `.github/workflows/`, `.bazelrc`, docs.

## Related feature documentation

- [`docs/dev/guides/ci.md`](../guides/ci.md) — gains § *Bazel check*.
- [`docs/dev/guides/bazel.md`](../guides/bazel.md) — the "CI runs no Bazel job" paragraph becomes § *CI*.

## Summary and background

The whole workspace is on Bazel after 10/10, but only developer hosts run it. This node adds a non-required `Bazel`
check that builds the Bazel targets a PR reaches plus their dependents, and runs the hermetic tests among them,
through the same acceptance runner developers use. The cache that makes it fast is the next node.

## Responsibility

- `scripts/bazel-affected.ts`: the change list → selection function (`selectTargets`), the full-rebuild trigger list
  (`fullRebuildReason`), the query parser (`parseQueryJsonl`), the acceptance-list emitter (`toAcceptanceList`) and a
  CLI that gathers the cumulative diff and the query output.
- `scripts/bazel-affected.test.ts`: its unit tests, plus a captured sample of the real query output
  (`scripts/fixtures/bazel-query-sample.jsonl`).
- `.github/workflows/bazel.yml`: gate → `Bazel` job on `macos-15`.
- `scripts/bazel-ci.test.ts`: the workflow pinned as data; both test files join `ci.yml`'s *CI script tests*.
- `.bazelrc`: the `ci` config.
- `.github/workflows/forcebuild.yml`: dispatch `bazel.yml` too.
- The policy reversal in `AGENTS.md`, `docs/dev/guides/bazel.md`, `docs/dev/guides/ci.md`, the
  `migration-to-bazel` skill (its rules and one lesson).

## Boundaries

- **No cache**: no `actions/cache`, no `--disk_cache` restore or save, no retention. That is 12/12.
- Not a required check; no ruleset change; not read by `snapshot.yml`.
- No change to any cargo job, `build-gate.yml` or the mode classifier.
- No Linux runner; no non-hermetic test runs.
- No `BUILD.bazel`, `MODULE.bazel` or `bazel/*.bzl` change.
- No new external service, and no third-party action beyond those the repo already uses (`actions/checkout`,
  `oven-sh/setup-bun`).

## Placement

Stack `#bazel-rust-3`, position **11 of 12**, base `feature/bazel-rust-3/tauri-desktop` (#1348). It sits at the tip
because a check of "every Bazel target" means something only once every crate is on Bazel (10/10), and because the
stack's own changes give this PR's CI its first full run.

## Dependencies

| Parent node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1340–#1348 (`#bazel-rust-3` 2–10) | every workspace crate on Bazel, their acceptance lists, `scripts/bazel-acceptance.sh` with `qemu-test` / `nonhermetic-test` | the check builds those targets and drives that runner | change a `BUILD.bazel`, the macro, or the runner's grammar |
| `build-gate.yml` (master) | `build` and `mode` outputs | the `Bazel` job's condition | change the gate |

## Draft PR contract

Commit 1: these documents. Commit 2: `scripts/bazel-affected.ts` exporting the five functions with their types and
bodies that throw `not implemented` and the two failing test files (59 of 60 fail; the one that passes is the guard
that `snapshot.yml` does not wait on `Bazel`, true before and after). `bazel.yml` and the captured query sample
(`scripts/fixtures/bazel-query-sample.jsonl`) land in green.

## Green wave

**Wave:** 1 of 2
**Greenable independently:** yes — every test is a pure function over fixtures or reads a workflow as data; none needs
a predecessor's behaviour. AC10 (the check green on this PR's own CI) does need the stack's Bazel build to pass on a
macOS runner.
**Concurrent with:** —
**Blocks:** 12/12 `bazel-ci-cache` (its jobs extend `bazel.yml`)

Real dependency edges: `n10 → n11 → n12`.

## Scope

- [x] `scripts/bazel-affected.ts` + tests + query sample (CLI arg and name-status parsing tested too)
- [x] `.github/workflows/bazel.yml`, `.bazelrc` `ci` config, `forcebuild.yml`
- [x] `scripts/bazel-ci.test.ts`; both tests in *CI script tests*
- [x] Docs: `AGENTS.md`, `bazel.md`, `ci.md`, skill rule + lesson 67
- [ ] The check green on this PR — needs #1340–#1348 green first (see *Green wave*)

## Technical changes

### State A

No workflow invokes Bazel. `scripts/bazel-acceptance.sh` runs named lists or `--all` on a developer host. `.bazelrc`
has no CI config.

### State B

`bazel.yml` runs on PRs and dispatches. A macOS job computes the cumulative diff, queries
`bazel query //... --output=streamed_jsonproto`, selects with `scripts/bazel-affected.ts`, writes
`$RUNNER_TEMP/bazel-affected.txt` and runs `scripts/bazel-acceptance.sh` on it (or reports `none`).

### Delta

| File | Change |
|---|---|
| `scripts/bazel-affected.ts` | new |
| `scripts/bazel-affected.test.ts`, `scripts/fixtures/bazel-query-sample.jsonl` | new |
| `scripts/bazel-ci.test.ts` | new |
| `.github/workflows/bazel.yml` | new |
| `.github/workflows/forcebuild.yml` | `gh workflow run bazel.yml` |
| `.github/workflows/ci.yml` | two test files in *CI script tests* |
| `.bazelrc` | `common:ci` block |
| `AGENTS.md`, `docs/dev/guides/{bazel,ci}.md`, `.agents/skills/migration-to-bazel/SKILL.md` | policy reversal, lesson |

## Green steps

1. Implement `fullRebuildReason`, `parseQueryJsonl`, `selectTargets`, `toAcceptanceList`; run
   `bun test scripts/bazel-affected.test.ts` (bun only — no cargo on this host).
2. Capture the real query sample on this host (Bazel only) and prove the parser on it.
3. CLI: `--master <ref> --head <sha> --query <file> --out <list>` and `--all --query <file> --out <list>`; prints
   `mode=…` and `targets=…` for `$GITHUB_OUTPUT`. Dry-run it here against this branch (selection only).
4. `bazel.yml`, `.bazelrc` `ci`, `forcebuild.yml`; `bun test scripts/bazel-ci.test.ts`.
5. Docs and the skill lesson.
6. Push, `#forcebuild`, read the `Bazel` run; fix what a clean macOS runner surfaces.

## Testing plan

- `scripts/bazel-affected.test.ts` — selection (AC1–AC5), parser on the captured sample (AC6).
- `scripts/bazel-ci.test.ts` — workflow properties (AC7, AC8).
- AC9 by review; AC10 by this PR's CI.

## Acceptance tests

| AC | Test |
|---|---|
| AC1–AC3 | `bazel-affected.test.ts` › *selection* |
| AC4–AC5 | `bazel-affected.test.ts` › *acceptance list* |
| AC6 | `bazel-affected.test.ts` › *query parser* |
| AC7–AC8 | `bazel-ci.test.ts` |

## Decisions & trade-offs

- **macOS runner, not Linux.** The Bazel layer is proven on macOS; Linux needs clang++ ≥ 21, glib, pipewire and
  webkit2gtk headers, which would need either apt.llvm.org (an external source) or a hermetic LLVM toolchain module
  (a new dependency). Open question to the operator; macOS is the default taken.
- **Graph from one `bazel query //...`, reverse closure in TypeScript**, rather than `rdeps(//..., set(files))`:
  `set()` fails on a file no target declares, and the pure closure is testable without Bazel.
- **The acceptance runner is the executor.** CI and developers run Bazel the same way; the list the job wrote is
  printed in its log.
- **Cumulative diff from `origin/master`**, like the mode classifier, so a stacked PR builds the stack's changes.
- **Separate workflow**, so a red `Bazel` run never holds the snapshot release (`snapshot.yml` waits on `CI` and
  `Web` only) and never looks like a cargo failure.

## Technical debt & production readiness

## Refactoring needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation results

### /validate-changes

2026-12-25, against `origin/feature/bazel-rust-3/tauri-desktop` (leak check: 3 commits, all this PR's).

- **Scope**: 15 files — `scripts/`, `.github/workflows/`, `.bazelrc`, docs. No Rust package, so no cargo build
  applies; the gate is `bun test ./scripts/bazel-affected.test.ts ./scripts/bazel-ci.test.ts` → **71 pass, 0 fail**.
- **Stack boundary**: no `BUILD.bazel`, `MODULE.bazel`, `bazel/*.bzl` or runner change; nothing from `## Dependencies`
  re-implemented; no cache step (12/12's).
- **Real graph**: on this host the selection read the real `bazel query //...` (1,551 rules, 120 packages) in ~0.3 s.
  A change to `tddy-git-exec/src/lib.rs` selects 77 builds + 1,059 tests (it is under every test through the stub
  git); `docs/` selects nothing; a full run is 266 builds, 1,249 tests, 18 non-hermetic (qemu, cgroups, host-root).
- **Finding (stack, not this PR's to fix)**: the predecessors are still at their contract stage — e.g.
  `bazel/acceptance/livekit-clis.txt` names `//packages/tddy-coder-cli:*`, whose `BUILD.bazel` does not exist yet, and
  494 listed tests are not in the query. A full `Bazel` run on this PR reports that until #1340–#1348 are green.
- **Security**: no secret; PR-controlled values reach shell only through `env:`; read-only permissions.
- Snapshot mode: full (off).

### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO
