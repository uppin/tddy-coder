# 2026-12-13 — Cumulative classification for stacked web-only PRs

**Type:** Bug Fix

Fixed the stacked-PR hole in the web-only CI classification (#1228): the build gate diffed only
the PR's own base, so a frontend-only PR stacked on an unmerged Rust-changing PR classified
`web-only` and ran its web shards against master snapshot binaries lacking the parent's Rust
changes. The mode is now classified on the **cumulative** diff — every file changed between the
merge-base with `master` and the PR head — so the whole stack decides it, fail-closed:

- `scripts/ci-web-only.ts`: `classificationFiles(changedFilesBetween, mergeBaseBetween, masterRef,
  head)` resolves the diff base as `mergeBaseBetween(masterRef, head)`; the CLI takes
  `--master <ref> --head <sha>` (both git lookups injected for tests). `--all` (master pushes,
  dispatches) still reports `full` without consulting the tree.
- `.github/workflows/build-gate.yml`: the decide step calls the classifier with
  `--master origin/master --head <sha>`; the full-history checkout the merge-base needs was
  already conditional on `pull_request`. Ordinary PRs against `master` classify exactly as before.
- `scripts/ci-web-only-stacked.test.ts` (new) pins: a stacked web-only PR whose ancestor touches
  Rust classifies `full`; an all-web stack still classifies `web-only`; the gate asks the
  classifier for the cumulative merge-base diff.

Operator decisions (2026-12-13): Q10/Q11 = A — standalone node of the `#snapshot-only` streak,
classify on the cumulative diff, fail-closed; staging a parent PR's CI artifacts was considered
and not chosen. Validation: 33 scoped bun tests pass
(`ci-web-only-stacked`/`ci-web-only-ci`/`ci-web-only`/`web-workflows`/`master-release-ci`);
`scripts/ci-web-only.ts` 121 → 153 production lines, under the 500 budget. Documented in
`docs/dev/guides/ci.md` § Web-only and docs-only PRs.
