# 2026-12-26 — A first Bazel build no longer times out on a slow link

`./install --desktop --build` failed on a fresh checkout with `cargo-bazel … splice … failed with exit code 256`.
crate_universe's splice downloads every crate in `Cargo.lock` into a `CARGO_HOME` of its own, and rules_rust stops it
after 600 s. Only CI and hosts with a hand-written `user.bazelrc` had a longer limit.

- **`.bazelrc`**: `CARGO_BAZEL_TIMEOUT=14400` for every host, so no `user.bazelrc` is needed. The `ci` config keeps
  1800.
- **`scripts/bazel-ci.test.ts`**: pins the default.
- **`docs/dev/guides/bazel.md`**: the splice downloads every crate, not only the index, and what its timeout looks like.
