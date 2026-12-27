//! A canary of `scripts/bazel-lint.sh`: one warning in code that only the host's platform compiles.
//! A lint of another platform sees an empty module, so each platform has its own.

#[cfg(target_os = "linux")]
pub fn canary() {
    let unused_on_linux = 1;
}

#[cfg(target_os = "macos")]
pub fn canary() {
    let unused_on_macos = 1;
}
