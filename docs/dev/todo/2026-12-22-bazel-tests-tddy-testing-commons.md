# 2026-12-22 — Bazel: `tddy-testing-commons` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 8/19 (`feature/bazel-rust-2/git-stub-local`, PR #1320) — run every test against a stub git

## Why it was deferred

`tddy-testing-commons` builds and tests under Bazel; one guard does not run there yet. cargo still runs it
(`./test -p tddy-testing-commons`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-testing-commons/tests/host_git_marker_guard.rs` | reads sibling packages |

`bazel/acceptance/git-stub-local.txt` lists the file as `excluded` with this TODO; `scripts/bazel-acceptance.sh`
checks that this file names it.

## What would close it

- **reads sibling packages** — the guard scans every crate's `tests/**/*.rs` for a direct `Command::new("git")`
  without a `host_git_until(` marker. It needs every crate's `-cargo-files` filegroup as `test_data`, which
  `#bazel-rust-2` 1/19 (sibling-sources, PR #1306) introduces in the other stack. Once both have landed, give the
  guard that `test_data` and drop the `excluded` line — the same close as `tddy-git-exec`'s
  `single_resolution_point.rs` (`docs/dev/todo/2026-12-22-bazel-tests-tddy-git-exec.md`).
