//! A canary of `scripts/bazel-lint.sh`: one warning behind `cfg(tddy_bazel_api)`, which only the
//! Bazel build sets (`.bazelrc`).

#[cfg(tddy_bazel_api)]
pub fn canary() {
    let unused_under_bazel = 1;
}
