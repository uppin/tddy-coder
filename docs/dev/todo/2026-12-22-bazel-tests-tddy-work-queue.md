# 2026-12-22 — Bazel: `tddy-work-queue` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 7/19 (`feature/bazel-rust-2/service-clients`, PR #1310) — build(bazel): build github, discovery, work-queue and the other service-client crates with Bazel

## Why it was deferred

`tddy-work-queue` builds under Bazel and every test but the one below runs there. I ran each planned exclusion (skill lesson 34): the
rest passed as they were. cargo still runs every one of them (`./test -p tddy-work-queue`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-work-queue/tests/bounded_queue_fetch.rs` | `queue_fetches_run_ssh_in_batch_mode` fails 17 of 20 sandboxed runs and 10 of 20 unsandboxed at a load average near 60: the test writes a fake `upload-pack` shell script with `fs::write` and `git` execs it under a two-second bound, and macOS's first exec of a freshly written file costs seconds, so the fetch is killed before the script runs (`the upload-pack ran and reported: NotFound`) |

`bazel/acceptance/service-clients.txt` lists each file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **a cold first exec of a script the test just wrote** — write the stub through `tddy_sandbox_fixtures::executable_script::write_executable_script`, which execs it once, untimed, before the timed part (`#bazel-rust-2` 5/19, PR #1308, skill lesson 44; the test then needs `tddy-sandbox-fixtures` in `Cargo.toml` `[dev-dependencies]` and in `dev_deps`). The guard in the writer is for `#!/bin/sh` scripts, and this script is one. Then delete the `excluded_tests` line, move the file to a `test` line, and prove it with `--runs_per_test=20` sandboxed. Do not give it `no-sandbox`: unsandboxed runs flake too (10 of 20), so it is the exec, not the sandbox.
