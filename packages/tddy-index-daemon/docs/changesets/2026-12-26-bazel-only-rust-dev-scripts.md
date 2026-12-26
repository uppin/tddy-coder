# 2026-12-26 — The production tests expect a Bazel build step

**Type:** Test

`detached_daemon_production` expects `./run-index-daemon` to record `scripts/bazel-bins.sh` as its build step, and its
header says how to run it from the checkout.

See the [cross-package entry](../../../../docs/dev/changesets/2026-12-26-bazel-only-rust-dev-scripts.md).
