# 2026-12-27 — CI checks only the changed Rust code; bring the other checks back one at a time

**Consent:** operator decision, 2026-12-27: CI builds, tests and lints the changed Rust code. The other checks are
added back one per PR.

Until then a merge is not checked beyond the changed code and its dependents; the shipped binaries are (the
check `Release build`, on `master` and on the pull requests whose change reaches one). A break that only a
test on the host shows, reaches `master` unseen.

## What is off, in the order to bring it back

| # | Check | Where | To switch it on |
|---|---|---|---|
| 1 | Tests that need something of the host (tag `external`). The end-to-end tests (tag `e2e`) are back: they run when a program they start changed | `--test_tag_filters` in `scripts/bazel-changed.ts` | drop the filter. These tests also need the setup [under the table](#what-the-external-tests-need) |
| 2 | `Bazel cache` (the downloads every Bazel job restores) and its retention | `bazel.yml` | delete the prefix from `bazel-cache` |
| 3 | `Rust build (shipped)`, whose deployment set the VM tests install | `ci.yml` | delete the prefix from `rust-build` |
| 4 | `Rust LiveKit e2e tests` | `ci.yml` | delete the prefix from `rust-livekit-e2e` |
| 5 | The VM tests | `vm-tests.yml` | `gh workflow enable vm-tests.yml`; the workflow is disabled on GitHub, its file is unchanged |
| 6 | The coverage capture: a real capture through Bazel (`scripts/bazel-coverage-check.ts`). Run it by hand until it is back | no job runs it | a step, with a time limit of its own, in a job that has already built `tddy-tools` |

### What the `external` tests need

On an `ubuntu-24.04` runner, before and around the test run:

- **Packages** (`sudo apt-get install -y --no-install-recommends pkg-config tmux openssh-client openssh-server ripgrep xorriso`):
  `pkg-config` for the `-sys` build scripts that probe the host; `tmux`, OpenSSH and `ripgrep`, which the
  `host-tools` tests run; `xorriso`, which the `qemu` tests start to make the seed ISOs (QEMU itself is
  `//bazel:qemu`, which Bazel builds). `scripts/bazel-capabilities.sh` names what each capability needs.
- **User namespaces** (`sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`): the jail suites make
  unprivileged user namespaces, which the image's AppArmor policy refuses. Without this they skip themselves, which
  the runner reports as a failure. It would also make Bazel switch its own actions to `linux-sandbox`, which
  `.bazelrc`'s `ci` config does not let it.
- **A delegated cgroup**: the `cgroups` tests make scopes under their own cgroup, which they inherit from the Bazel
  server. So stop a server already running in the runner's cgroup, and let the run start one inside a unit whose
  cgroup subtree is delegated to this user:

  ```bash
  scripts/bazel-run.sh shutdown
  sudo systemd-run --pipe --wait --collect --quiet --same-dir \
    -p Delegate=yes -p User="$(id -un)" -p LimitNOFILE=65536 -p TasksMax=infinity --setenv=HOME="$HOME" -- \
    "$PWD/scripts/bazel-acceptance.sh" --capabilities host-tools,host-root,cgroups,qemu <list>
  ```

The prefix is `inputs.disabled_checks && ` in a job's `if`. Each PR also takes its jobs out of `SWITCHED_OFF` in
`scripts/switched-off-checks.test.ts`, and the last one deletes that file, the input and this entry.

**No job that is off may be named `Rust build`, `Rust tests` or `Rust lint`.** A skipped check satisfies the ruleset,
so it would let a PR merge while the real check still runs.

**To run a check before bringing it back**, start its workflow by hand on the branch with `disabled_checks` set:
`gh workflow run ci.yml --ref <branch> -f disabled_checks=true`.
