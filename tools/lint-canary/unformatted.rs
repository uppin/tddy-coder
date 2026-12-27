//! A canary of `scripts/bazel-lint.sh`: code rustfmt would rewrite, and clippy accepts.
//! `--fix-format` must never reach this directory.

pub fn canary( ) -> u8 {  1 }
