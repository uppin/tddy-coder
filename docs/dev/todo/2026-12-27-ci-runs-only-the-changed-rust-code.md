# 2026-12-27 — CI checks only the changed Rust code; bring the other checks back one at a time

**Consent:** operator decision, 2026-12-27: CI builds, tests and lints the changed Rust code. The other checks are
added back one per PR.

Until then a merge is not checked beyond the changed code and its dependents; the shipped binaries are (the
check `Release build`, on `master` and on the pull requests whose change reaches one). A break that only a
test on the host or a web test shows, reaches `master` unseen.

## What is off, in the order to bring it back

| # | Check | Where | To switch it on |
|---|---|---|---|
| 1 | Tests that need something of the host (tag `external`). The end-to-end tests (tag `e2e`) are back: they run when a program they start changed | `--test_tag_filters` in `scripts/bazel-changed.ts` | drop the filter. These tests also need the tools and the cgroup unit of the `Bazel shard` job |
| 2 | `Bazel cache` (the downloads every Bazel job restores) and its retention | `bazel.yml` | delete the prefix from `bazel-cache` |
| 3 | The release build (`-c opt`) | `bazel-release-check` in `bazel.yml` | replaced by the check `Release build`; delete it with row 4 |
| 4 | `Bazel selection`, the four shards and their sum `Rust tests (all shards)` | `bazel.yml` | only if one runner no longer holds a change to everything; otherwise delete them |
| 5 | `Rust build (shipped)`, whose deployment set the VM tests install | `ci.yml` | delete the prefix from `rust-build` |
| 6 | `Web build`, `Web lint`, `Web tests` | `web.yml` | delete the prefix from every job; its web bundle upload is gone — the snapshot takes the bundle from the check `Release build` |
| 7 | `Storybook build` | `storybook.yml` | the same |
| 8 | `Rust LiveKit e2e tests` | `ci.yml` | delete the prefix from `rust-livekit-e2e` |
| 9 | The snapshot after a push to `master`: its web bundle, packages and desktop bundles, and the publishing | `release-e2e.yml`, `snapshot.yml` | delete `&& github.event_name == 'workflow_dispatch'` from those jobs and the `false` in the condition of `publish`, once a desktop build no longer costs two runners an hour each |
| 10 | The VM tests | `vm-tests.yml` | `gh workflow enable vm-tests.yml`; the workflow is disabled on GitHub, its file is unchanged |

The prefix is `inputs.disabled_checks && ` in a job's `if`. Each PR also takes its jobs out of `SWITCHED_OFF` in
`scripts/switched-off-checks.test.ts`, and the last one deletes that file, the input and this entry.

**No job that is off may be named `Rust build`, `Rust tests` or `Rust lint`.** A skipped check satisfies the ruleset,
so it would let a PR merge while the real check still runs.

**To run a check before bringing it back**, start its workflow by hand on the branch with `disabled_checks` set:
`gh workflow run ci.yml --ref <branch> -f disabled_checks=true`.
