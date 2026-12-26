# 2026-12-26 — `tddy-room-testkit`'s acceptance test does not build on Bazel

**Category:** Found by `#flat-deps` 9/15 (#1379); present on `master` `9d4918d81` before it
**Source:** `bazel build //packages/tddy-room-testkit:all`

`packages/tddy-room-testkit/BUILD.bazel` lists the library's `deps` and no `dev_deps`, so
`:test-session_room_exec_tool_acceptance` fails with `E0433: unresolved module or unlinked crate`
(`tddy_core`, `tddy_session_lifecycle`, `tddy_workspace_bins`, …). Cargo builds it; CI runs cargo.

## What would close it

Give the target its test dependencies once every crate they name is on Bazel
(`tddy-session-lifecycle` and `tddy-daemon-rpc` arrive with `#bazel-rust-3`), or list the test in
`excluded_tests` with the reason.
