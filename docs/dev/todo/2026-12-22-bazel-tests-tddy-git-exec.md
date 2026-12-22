# 2026-12-22 — Bazel: `tddy-git-exec` tests left out of the Bazel build

**Category:** Future enhancement
**Source:** `#bazel-rust-2` 3/19 (`feature/bazel-rust-2/git-seam`, PR #1318) — resolve the git executable at one point

## Why it was deferred

`tddy-git-exec` builds under Bazel and its resolution tests run there, but its guard does not yet. cargo still runs
it (`./test -p tddy-git-exec`, CI).

| Test | Why it is left out |
|---|---|
| `packages/tddy-git-exec/tests/single_resolution_point.rs` | reads sibling packages |

`bazel/acceptance/git-seam.txt` lists the file as `excluded` with this TODO; `scripts/bazel-acceptance.sh` checks
that this file names it.

## What would close it

- **reads sibling packages** — the guard scans every crate's `src/**/*.rs` for `Command::new("git")`. It needs every
  crate's `-cargo-files` filegroup (and `//:cargo-files-off-bazel`) as `test_data`, which `#bazel-rust-2` 1/19
  (sibling-sources, PR #1306) introduces in the other stack. Once both have landed, give the guard that `test_data`
  and drop the `excluded` line, as the satellite tests do.
