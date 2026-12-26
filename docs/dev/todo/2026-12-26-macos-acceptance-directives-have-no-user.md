# 2026-12-26 — The acceptance runner's `macos-build` / `macos-test` directives have no user

**Category:** Cleanup
**Source:** [#1400](https://github.com/uppin/tddy-coder/pull/1400) (`#bazel-only-rust` 3/16)

## What is left

`scripts/bazel-acceptance.sh` reads `macos-build <label>` and `macos-test <label>`, for a target incompatible with
Linux. `tddy-desktop` was the only one; no acceptance list names either now, and no script test covers them.

## Why deferred

[#1399](https://github.com/uppin/tddy-coder/pull/1399) rewrites the runner and reads the `on_macos` these directives
introduced, so removing them beside it breaks the script without a merge conflict at that line.

## What would close it

Once #1399 is on `master`: delete the two directives (the header comment, the `case` arm, the report of skipped labels,
and the guide's list of directives), keeping `on_macos` for the seatbelt run. Keep them if a macOS-only target has
appeared by then.
