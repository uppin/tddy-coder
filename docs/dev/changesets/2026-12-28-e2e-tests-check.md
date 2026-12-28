# 2026-12-28 — The check `E2E tests` runs the e2e tests

**Type:** CI

- **Now** the check `E2E tests` (`.github/workflows/release-e2e.yml`) waits for `Release build` and `E2E rig build`, restores exactly the two cache entries they saved, and runs the e2e tests with them (`scripts/bazel-e2e.sh test --prebuilt`). It compiles nothing: Bazel naming work it did itself fails the check.
- On `master` it always runs; on a pull request when the change reaches a rig or the program the rigs start. Such a change builds the release binaries too, because the rigs run against them (`scripts/release-scope.ts`, `selection`).
- `scripts/bazel-e2e.sh` grew the `test [--prebuilt]` command, and `scripts/bazel-livekit.sh` takes Bazel options before the labels. The e2e tests run in `Rust tests` as well, until `E2E tests` is a required check. The LiveKit e2e test had run in no check since `Rust LiveKit e2e tests` was switched off; it runs again.
- What a crate's build script compiles no longer records the directory it was built in (`bazel/rules-rust-c-prefix-map.patch`, for every crate; `bazel/scratch-out-dir-at-run-time.patch` for `scratch`), and `webrtc-sys` no longer names its objects after it (`bazel/webrtc-sys-out-dir.patch`). That directory differs in every run, so the release build and the rig build produced different bytes for the same crate, and the first three trials of the check had to compile 49, 3 and 3 steps again.
