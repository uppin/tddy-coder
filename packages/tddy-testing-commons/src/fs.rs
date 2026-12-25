//! Shared filesystem helpers for tests.

use std::path::PathBuf;

/// Create a unique temp directory with `label` in the name.
///
/// The directory is removed and re-created fresh. Returns the path.
pub fn temp_session_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tddy-test-{}-{}", label, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp session dir");
    dir
}

/// Create a unique isolated tddy home directory for use as `tddy_data_dir` in tests.
///
/// Each call returns a fresh directory with a UUID suffix so parallel tests do not collide.
/// The caller is responsible for cleanup (e.g. by keeping the returned path in scope alongside
/// a `tempfile::TempDir` guard, or simply letting the OS clean up `/tmp` at reboot).
pub fn tddy_test_home() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tddy-test-home-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).expect("create tddy_test_home dir");
    dir
}
