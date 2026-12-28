//! The egress log path of a sandbox: where the jail's diagnostics are written.
//!
//! All paths are written under the session's egress dir so the host daemon and acceptance tests can
//! inspect sandbox failures without parsing inherited stderr. The log names themselves are the
//! interface's (`tddy-sandbox/api`); the path rule is this pure function.

use std::path::{Path, PathBuf};

/// Path for a named egress log file.
pub fn egress_log_path(egress_dir: &Path, filename: &str) -> PathBuf {
    egress_dir.join(filename)
}
