# 2026-12-27 — CI runs only `Rust lint`; bring the other checks back one at a time

**Consent:** operator decision, 2026-12-27: CI runs only `Rust lint` until the others are added back, one per PR.

Until then **nothing tests or builds a merge**. The required checks `Rust tests` and `Rust build` are placeholders
that pass at once, because the ruleset requires their names. A break that only a build or a test shows reaches
`master` unseen.

## What is off, in the order to bring it back

| # | Check | Where | To switch it on |
|---|---|---|---|
| 1 | The lint of what depends on a changed target (its reverse dependencies) | `lintScope` in `scripts/bazel-affected.ts` | add the reverse closure `selectTargets` already uses. Today a caller that no longer compiles is not seen |
| 2 | `Bazel cache` (the downloads every Bazel job restores) and its retention | `bazel.yml` | delete the prefix from `bazel-cache` |
| 3 | `Rust tests`: `Bazel selection`, four shards, the release build | `bazel.yml` | delete the prefix from `bazel-select` and `bazel`, delete `rust-tests-placeholder` |
| 4 | `Rust build` | `ci.yml` | delete the prefix from `gate` and `rust-build`, delete `rust-build-placeholder` |
| 5 | `Generated code`, which also runs the tests of the CI scripts | `ci.yml` | delete the prefix from `generated-code` |
| 6 | `Web build`, `Web lint`, `Web tests` | `web.yml` | delete the prefix from every job |
| 7 | `Storybook build` | `storybook.yml` | the same |
| 8 | `Rust LiveKit e2e tests` | `ci.yml` | delete the prefix from `rust-livekit-e2e` |
| 9 | `Rust build (arm64)`, the snapshot packages and the desktop bundles | `ci.yml` | delete the prefix from each |
| 10 | Publishing the snapshot after a push to `master` | `snapshot.yml` | delete the `false` in the condition of `publish`; needs 3, 4, 6 and 9 |
| 11 | The VM tests | `vm-tests.yml` | `gh workflow enable vm-tests.yml`; the workflow is disabled on GitHub, its file is unchanged |

The prefix is `inputs.disabled_checks && ` in a job's `if`. Each PR also takes its jobs out of `SWITCHED_OFF` in
`scripts/switched-off-checks.test.ts`, and the last one deletes that file, the input and this entry.

**To run a check before bringing it back**, start its workflow by hand on the branch with `disabled_checks` set:
`gh workflow run ci.yml --ref <branch> -f disabled_checks=true`.
