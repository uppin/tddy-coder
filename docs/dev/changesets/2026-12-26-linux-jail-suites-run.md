# 2026-12-26 — The Linux jail suites run, and what they found is fixed

**Type:** Fix

The first `Bazel` run that reached the Linux jail tests (51953621325) failed them. This change fixes what they
found, runs the jail tests that were still skipping themselves, and repairs how a dispatched run reports.

## The jail

- **`tddy-sandbox-cgroups`:** a read-only remount keeps the host mount's `ro`, `nosuid`, `nodev` and `noexec`,
  which the kernel locks in a user namespace (`EPERM` otherwise: an `/etc/resolv.conf` linking into `/run` was
  enough). The flags are read from the host path before the jail is built. A failed spawn names its step and path.
- **`tddy-sandbox`:** the Linux platform baseline grants its library directories `exec`. The jail mounted them
  `noexec`, where no dynamically linked program starts.

## The tests

- **The jail suites of `tddy-session-lifecycle`** are `cgroups` and `seatbelt` targets, and their Bazel target
  delivers `tddy-sandbox-runner`, which it did not.
- **Never run until now, and stale:** `stdio_piping_acceptance` asked for stdio in the argv rather than on the plan
  (#799); the Linux `claude` start did not install the sandbox RPC bridge; the refusal of a sandboxed start assumed
  that every non-macOS host lacks a jail. The refusal has its own hermetic suite,
  `sandbox_start_refusal_acceptance`.

## The `Bazel` check's reports

- **`Bazel result`**, the run's last job, posts a dispatched run's outcome as the commit status `Bazel`, and each
  shard's as `Bazel / tests shard i/4`. `forcebazel.yml` no longer waits on `workflow_run`, which did not fire for a
  run that `GITHUB_TOKEN` had dispatched.
- **The shards publish no check run.** GitHub filed them under another workflow. They annotate their own job and
  keep a `bazel-report-i` artifact, which `scripts/ci-status.sh` reads.

## Known security limit, not fixed

A Linux jail does not confine writes: a sandboxed session, its *In sandbox* shell tab included, writes wherever the
daemon's user can. `a_jailed_shell_tab_cannot_write_outside_its_grants` is ignored for it
([pivot_root](../todo/2026-06-28-tddy-sandbox-cgroups.md)).

## TODO entries

- Extended: the `pivot_root` entry (`2026-06-28`), with the ignored test as its acceptance criterion.
- Narrowed: the userns-probe entry (`2026-08-02`: the error now names the failing step), the Linux-jail entry
  (`2026-11-02`) and the capability-run entry (`2026-12-26`).
