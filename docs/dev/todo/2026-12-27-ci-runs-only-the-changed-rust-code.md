# 2026-12-27 — CI checks only the changed Rust code; bring the other checks back one at a time

**Consent:** operator decision, 2026-12-27: CI builds, tests and lints the changed Rust code. The other checks are
added back one per PR.

Until then a merge is not checked beyond the changed code and its dependents; the shipped binaries are (the
check `Release build`, on `master` and on the pull requests whose change reaches one). A break that only a
test on the host shows, reaches `master` unseen.

## What is off, in the order to bring it back

| # | Check | Where | To switch it on |
|---|---|---|---|
| 1 | The `qemu` tests that need something of the host (tags `external` and `qemu`) | `NOT_OFFERED` in `scripts/bazel-affected.ts`, and the job `Test changed Rust code with host tools` in `bazel.yml` | run them in that job. They also need the setup [under the table](#what-the-qemu-tests-need) |
| 2 | `Bazel cache` (the downloads every Bazel job restores) and its retention | `bazel.yml` | delete the prefix from `bazel-cache` |
| 3 | `Rust build (shipped)`, whose deployment set the VM tests install | `ci.yml` | delete the prefix from `rust-build` |
| 4 | `Rust LiveKit e2e tests` | `ci.yml` | delete the prefix from `rust-livekit-e2e` |
| 5 | The VM tests | `vm-tests.yml` | `gh workflow enable vm-tests.yml`; the workflow is disabled on GitHub, its file is unchanged |
| 6 | The coverage capture: a real capture through Bazel (`scripts/bazel-coverage-check.ts`). Run it by hand until it is back | no job runs it | a step, with a time limit of its own, in a job that has already built `tddy-tools` |

### What the `qemu` tests need

Beyond what the job `Test changed Rust code with host tools` sets up:

- **A package:** `xorriso`, which these tests start to make the seed ISOs; `ssh` and `ssh-keygen` are in the job
  already. QEMU itself is `//bazel:qemu`, which Bazel builds (`scripts/bazel-qemu.sh` puts it first on the tests' `PATH`,
  as `scripts/bazel-acceptance.sh --capabilities qemu` does). `scripts/bazel-capabilities.sh` names what the capability
  needs.

The prefix is `inputs.disabled_checks && ` in a job's `if`. Each PR also takes its jobs out of `SWITCHED_OFF` in
`scripts/switched-off-checks.test.ts`, and the last one deletes that file, the input and this entry.

**No job that is off may be named `Rust build`, `Rust tests` or `Rust lint`.** A skipped check satisfies the ruleset,
so it would let a PR merge while the real check still runs.

**To run a check before bringing it back**, start its workflow by hand on the branch with `disabled_checks` set:
`gh workflow run ci.yml --ref <branch> -f disabled_checks=true`.
