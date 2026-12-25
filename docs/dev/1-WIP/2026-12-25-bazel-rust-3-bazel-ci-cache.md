# Changeset: Bazel for the Rust crates, streak 3 — a Bazel CI cache written by master, restored by PRs, with retention

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Feature (CI / build infrastructure)
**Complexity**: 3 — two pure decisions (prune, retention) with a small CLI, cache steps and a privileged job in one workflow, cache-budget documentation
**Snapshot mode:** full
**PR**: [#1363](https://github.com/uppin/tddy-coder/pull/1363) · **Branch**: `feature/bazel-rust-3/bazel-ci-cache` · **Title**: `ci(bazel): publish the Bazel cache from master, reuse it in PRs, keep one entry (#bazel-rust-3 12/12)`
**PRD**: [2026-12-25-bazel-rust-3-bazel-ci-cache-prd.md](./2026-12-25-bazel-rust-3-bazel-ci-cache-prd.md)

## Initial Discovery

11/12 ([#1362](https://github.com/uppin/tddy-coder/pull/1362)) recorded the CI shape; the facts this node rests on:

- **The repository's Actions cache today** (`ci.md` § Caching and the 10 GB budget): the nix store (`Rust build` only,
  capped 5 GB), `Swatinem/rust-cache` keys `lint` (registry only), `test-shard-1..3`, `build`, `build-arm64` — written
  only on `master` through the `Cache feed` jobs — and `webrtc-<tag>-<triple>` (~150 MB each). On 2026-12-06 the
  budget was over by a few GB and an evicted `test-shard-2` key cost 41 minutes.
- **GitHub's rules** (<https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching>, read
  2026-12-25): 10 GB per repository, raisable by an admin with usage beyond 10 GB billed; entries unread for over 7 days
  are removed; past the limit GitHub saves the new entry and evicts by last access. A run restores caches of its own
  branch or the default branch, a `pull_request` run also its base branch; a `pull_request` save is scoped to
  `refs/pull/<n>/merge`. An existing key cannot be overwritten. 200 uploads and 1,500 downloads per minute.
- **Deleting an entry**: `gh cache delete <id>` (`DELETE /repos/{owner}/{repo}/actions/caches/{id}`) needs
  `actions: write` — the *Managing caches* page; confirmed by the retention job's first run.
- **This host**: the shared disk cache sits at its 10 GB cap and the repository cache at 8.8 GB, most of it the
  extracted repo contents cache of every worktree.

## Prerequisites

- The Step 2b verdicts of 11/12 ([#1362](https://github.com/uppin/tddy-coder/pull/1362)) apply unchanged: #1357 and #1355
  ⚠ During (new packages and non-hermetic tags need nothing here), #1358/#1359/#1360/#1361 unrelated, no claimed code issue.
- **Cache budget — open question to the operator.** The repository's 10 GB is already over budget (ci.md, 2026-12-06).
  A Bazel entry of up to `BAZEL_CACHE_MAX_GB` will push GitHub's LRU eviction onto the least recently read cargo keys.
  Options: (a) a repository admin raises the cache limit (usage beyond 10 GB is billed); (b) keep the ceiling low and
  accept the misses; (c) a remote cache service (external, not approved). This node ships (b) with a 4 GB ceiling that
  works either way, and reads the real entry size from its first `master` run.
- **Bazel disk-cache mtime on read — verified 2026-12-25 on this host (Bazel 9.3.3).** Built
  `//packages/tddy-workspace-bins` into an empty `--disk_cache`, wrote a marker, `bazel clean`, built again: 3 disk-cache
  hits, and 7 of the 13 entries were newer than the marker — every `ac/` entry and every output blob in `cas/`. The 6
  untouched were `cas/` copies of the action and command protos (a `cas/` name equal to an `ac/` name, and small
  sibling blobs), which a hit never reads. So "delete what is older than the marker" keeps everything a later hit needs.

## Affected packages

None of the Rust or web packages. `scripts/`, `.github/workflows/bazel.yml`, `.bazelrc`, docs.

## Related feature documentation

- [`docs/dev/guides/ci.md`](../guides/ci.md) § Caching and the 10 GB budget, § Bazel check.
- [`docs/dev/guides/bazel.md`](../guides/bazel.md) § CI.

## Summary and background

11/12 made the `Bazel` check; every run is cold. This node lets `master` publish one trimmed, size-capped Bazel cache
entry per os/arch that PRs restore and never write, and deletes the previous entry after each save.

## Responsibility

- `scripts/bazel-cache.ts`: `entriesToPrune`, `pruneDiskCache`, `sizeVerdict`, `cachesToDelete` and a CLI
  (`prune <dir> --marker <file> --max-gb <n>`, `retention --prefix <p>`), the latter over `gh cache list` / `gh cache
  delete` (gh is on every runner).
- `scripts/bazel-cache.test.ts`, `scripts/bazel-cache-ci.test.ts`; both in `ci.yml`'s *CI script tests*.
- `.github/workflows/bazel.yml`: `push` to `master`, restore, marker, prune + verdict, save, the retention job.
- `.bazelrc`: `common:ci --repo_contents_cache=`.
- `scripts/bazel-ci.test.ts`: the 11/12 assertion "keeps no cache" becomes "restores only on PRs".
- `docs/dev/guides/ci.md`, `docs/dev/guides/bazel.md`; a skill lesson if green hits one.

## Boundaries

- No external service, no third-party action: `actions/cache/restore` and `actions/cache/save` are GitHub's.
- No PR-scoped entries, no change to the cargo or nix cache keys, no ruleset change.
- No change to the selection (`scripts/bazel-affected.ts`) beyond a push being `--all`.

## Placement

Stack `#bazel-rust-3`, position **12 of 12**, base `feature/bazel-rust-3/bazel-pr-checks` (11/12). It extends the
workflow 11/12 creates, so it cannot sit lower.

## Dependencies

| Parent node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| 11/12 `bazel-pr-checks` | `bazel.yml` (gate, `Bazel` job, selection, acceptance runner), `.bazelrc` `ci` config, `scripts/bazel-ci.test.ts` | adds cache steps and a job to that workflow and a flag to that config | change the selection, the runner, the gate condition or the runner OS |

## Draft PR contract

Commit 1: these documents. Commit 2: `scripts/bazel-cache.ts` exporting the four functions with their types and bodies
that throw `not implemented`, and the two failing test files (20 of 20 fail). The workflow changes land in green.

## Green wave

**Wave:** 2 of 2
**Greenable independently:** no — `bazel-cache-ci.test.ts` reads 11/12's `bazel.yml`, and the cache steps wrap its
job; 11/12 must be green first. The pure tests (`bazel-cache.test.ts`) need nothing from it.
**Concurrent with:** —
**Blocks:** —

Real dependency edges: `n10 → n11 → n12`.

## Scope

- [ ] `scripts/bazel-cache.ts` + tests
- [ ] `bazel.yml` cache steps and retention job; `.bazelrc`; 11/12's assertion updated
- [ ] `bazel-cache-ci.test.ts`; both tests in *CI script tests*
- [ ] Docs
- [ ] CI green on this PR (cold restore path)

## Technical changes

### State A

`bazel.yml` runs on PRs and dispatches, cold every time; no cache step; read-only permissions.

### State B

`bazel.yml` also runs on `master` pushes (full). Every run restores the newest `bazel-v1-<os>-<arch>-xcode<v>-` entry.
A `master` run writes a marker, builds, prunes to its working set, checks the ceiling, saves a new entry and hands the
key to `Bazel cache retention`, which deletes the older `master` entries of that prefix.

### Delta

| File | Change |
|---|---|
| `scripts/bazel-cache.ts`, `scripts/bazel-cache.test.ts`, `scripts/bazel-cache-ci.test.ts` | new |
| `.github/workflows/bazel.yml` | push trigger, cache steps, retention job |
| `.github/workflows/ci.yml` | two tests in *CI script tests* |
| `.bazelrc` | `common:ci --repo_contents_cache=` |
| `scripts/bazel-ci.test.ts` | "keeps no cache" → "restores only on PRs" |
| `docs/dev/guides/{ci,bazel}.md` | cache, budget, retention |

## Green steps

1. Implement the four functions; `bun test scripts/bazel-cache.test.ts`.
2. Verify on this host (Bazel only) that a disk-cache hit updates the entry's mtime; record the result here.
3. Workflow steps and the retention job; `bun test scripts/bazel-cache-ci.test.ts scripts/bazel-ci.test.ts`.
4. Docs.
5. Push; this PR's run takes the cold path (restore misses, no save on a PR) and must stay green.

## Testing plan

- `scripts/bazel-cache.test.ts` — AC1–AC3 (the prune command against a temporary directory).
- `scripts/bazel-cache-ci.test.ts` — AC4, AC5.
- AC6 by review; AC7 after merge.

## Acceptance tests

| AC | Test |
|---|---|
| AC1 | `bazel-cache.test.ts` › *retention* |
| AC2 | `bazel-cache.test.ts` › *prune* |
| AC3 | `bazel-cache.test.ts` › *size ceiling* |
| AC4–AC5 | `bazel-cache-ci.test.ts` |

## Decisions & trade-offs

- **`actions/cache` of the disk cache, not a remote cache.** First-party, no service to run. A remote cache would
  fetch per action instead of a multi-GB tarball per run, but needs an external service (not approved).
- **Master-only writes.** A PR's entry is scoped to `refs/pull/<n>/merge` and readable only by that PR, yet counts
  against the shared 10 GB; letting PRs write is the starvation the request asks to avoid.
- **Keep one entry, delete on save** rather than relying on the 7-day rule: every `master` push would otherwise add a
  multi-GB entry, and LRU would evict cargo keys long before 7 days.
- **Trim to the working set** so an entry never grows with outputs the tree stopped producing.
- **The privileged job is separate** so no step that runs PR code holds `actions: write`.

## Technical debt & production readiness

## Refactoring needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation results

### /validate-changes
### /validate-tests
### /validate-prod-ready
### /analyze-clean-code

## TODO
