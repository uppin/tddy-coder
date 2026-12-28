//! The session-directory layout: where sessions live under a tddy data directory, the slug a
//! feature description becomes, and where a session keeps its plan artifacts.
//!
//! The writers that fill a session directory — session files, artifact markdown — are the
//! implementation's ([`tddy_session_store::output`]); this interface holds only the path shapes.

use std::path::{Path, PathBuf};

/// Subdirectory name for session directories under a base path.
pub const SESSIONS_SUBDIR: &str = "sessions";

/// Generate a directory name from the feature description: YYYY-MM-DD-<slug>.
pub fn slugify_directory_name(feature: &str) -> String {
    let date = format_date_today();
    let slug = slugify(feature, 50);
    format!("{}-{}", date, slug)
}

/// Root directory for plan markdown and other workflow artifacts — `session_dir/artifacts/`.
#[inline]
pub fn plan_artifacts_root(session_dir: &Path) -> PathBuf {
    tddy_workflow::session_artifacts_root(session_dir)
}

/// Profile-aware default for the tddy data dir root.
/// - debug: `Some("tmp/.tddy")` (repo-local, CWD-relative)
/// - release: `None` (callers resolve per-user `$HOME/.tddy`)
pub fn default_tddy_data_dir() -> Option<PathBuf> {
    default_tddy_data_dir_for(cfg!(debug_assertions))
}

/// Testable split: `debug=true` → `Some("tmp/.tddy")`, `debug=false` → `None`.
pub fn default_tddy_data_dir_for(debug: bool) -> Option<PathBuf> {
    debug.then(|| PathBuf::from("tmp").join(".tddy"))
}

fn format_date_today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn slugify(s: &str, max_len: usize) -> String {
    let mut out = String::with_capacity(s.len().min(max_len));
    let mut prev_space = false;
    for c in s.chars().take(max_len) {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_lowercase().next().unwrap_or(c));
            prev_space = false;
        } else if (c.is_whitespace() || c == '-' || c == '_') && !prev_space && !out.is_empty() {
            out.push('-');
            prev_space = true;
        }
    }
    out.trim_matches('-').to_string()
}
