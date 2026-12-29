# 2026-12-29 — The tests that need host tools run on CI for the code a change reaches

- `bazel.yml` has a job `Test changed Rust code with host tools`: the changed tests, and the dependent ones, that carry
  `host-tools`, `host-root` or `cgroups` and none of `livekit`, `qemu`, `web` and `web-rust`. It starts only when
  `scripts/bazel-affected.ts` lists one (`host-tests.txt`), and runs them in a unit with a delegated cgroup subtree
  (`scripts/bazel-changed.ts test --host-tools`).
- A test that skips itself fails the job. The detection is `scripts/bazel-skips.sh`, which
  `scripts/bazel-acceptance.sh --capabilities` uses too.
- Its check `Rust tests with host tools` is not one the ruleset requires.
- A flaky test among these is not noticed: Bazel never looks up the result of an `external` test.
