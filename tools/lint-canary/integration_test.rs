//! A canary of `scripts/bazel-lint.sh`: a test whose one warning only a lint of test targets sees.

#[test]
fn holds_a_warning() {
    let unused_in_a_test = 1;
}
