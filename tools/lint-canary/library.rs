//! A canary of `scripts/bazel-lint.sh`: a library with one warning, which the lint must reject.

use std::fmt::Write as _;

/// Nothing here writes, so the import above is unused.
pub fn canary() {}
