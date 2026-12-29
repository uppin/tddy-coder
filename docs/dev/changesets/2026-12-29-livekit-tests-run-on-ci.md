# 2026-12-29 — The tests that need LiveKit run on CI for the code a change reaches

**Type:** CI

- `bazel.yml` has a job `Test changed Rust code with LiveKit`: the changed tests, and the dependent ones, that are tagged
  `livekit` and none of `e2e`, `qemu`, `web`, `web-rust`, `host-tools`, `host-root` and `cgroups`. It starts only when
  `scripts/bazel-affected.ts` lists one (`livekit-tests.txt`), and runs them against one server
  (`scripts/bazel-changed.ts test --livekit`, through `scripts/bazel-livekit.sh`).
- Its check is `Rust LiveKit e2e tests`, which the ruleset does not require. `ci.yml` has no LiveKit job.
- A flaky test among these is not noticed: Bazel never looks up the result of an `external` test.
