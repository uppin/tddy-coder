//! A canary of `scripts/bazel-lint.sh`: a warning only clippy raises. rustc accepts this file, so
//! it is rejected only when clippy itself runs.

pub fn canary(values: &[u8]) -> bool {
    values.len() == 0
}
