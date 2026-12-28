# 2026-12-27 — CI checks only the changed Rust code; bring the other checks back one at a time

**Consent:** operator decision, 2026-12-27: CI builds, tests and lints the changed Rust code. The other checks are
added back one per PR.

Until then a merge is not checked beyond the crates it changes. A caller in another crate that no longer compiles, a
break that only a release build, a test on the host or a web test shows, all reach `master` unseen.

## What is off, in the order to bring it back

| # | Check | Where | To switch it on |
|---|---|---|---|
| 1 | What depends on a changed crate (its reverse dependencies) | `changedScope` in `scripts/bazel-affected.ts` | add the reverse closure `selectTargets` already uses |
| 2 | Tests that need something of the host (tag `external`). The end-to-end tests (tag `e2e`) are back: they run when a program they start changed | `--test_tag_filters` in `scripts/bazel-changed.ts` | drop the filter. These tests also need the tools and the cgroup unit of the `Bazel shard` job |
| 3 | `Bazel cache` (the downloads every Bazel job restores) and its retention | `bazel.yml` | delete the prefix from `bazel-cache` |
| 4 | The release build (`-c opt`) | `bazel-release-check` in `bazel.yml` | let it follow the selection of the changed code |
| 5 | `Bazel selection`, the four shards and their sum `Rust tests (all shards)` | `bazel.yml` | only if one runner no longer holds a change to everything; otherwise delete them |
| 6 | `Rust build (shipped)`, whose binaries other jobs download | `ci.yml` | delete the prefix from `rust-build` |
| 7 | `Web build`, `Web lint`, `Web tests` | `web.yml` | delete the prefix from every job |
| 8 | `Storybook build` | `storybook.yml` | the same |
| 9 | `Rust LiveKit e2e tests` | `ci.yml` | delete the prefix from `rust-livekit-e2e` |
| 10 | `Rust build (arm64)`, the snapshot packages and the desktop bundles | `ci.yml` | delete the prefix from each |
| 11 | Publishing the snapshot after a push to `master` | `snapshot.yml` | delete the `false` in the condition of `publish`; needs 6, 7 and 10 |
| 12 | The VM tests | `vm-tests.yml` | `gh workflow enable vm-tests.yml`; the workflow is disabled on GitHub, its file is unchanged |

The prefix is `inputs.disabled_checks && ` in a job's `if`. Each PR also takes its jobs out of `SWITCHED_OFF` in
`scripts/switched-off-checks.test.ts`, and the last one deletes that file, the input and this entry.

**No job that is off may be named `Rust build`, `Rust tests` or `Rust lint`.** A skipped check satisfies the ruleset,
so it would let a PR merge while the real check still runs.

**To run a check before bringing it back**, start its workflow by hand on the branch with `disabled_checks` set:
`gh workflow run ci.yml --ref <branch> -f disabled_checks=true`.
