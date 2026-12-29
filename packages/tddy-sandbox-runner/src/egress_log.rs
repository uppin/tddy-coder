//! The egress log's diagnostics: appending a line and reading the jail's logs back for host-side
//! error messages. The log names are the sandbox `:api`'s; the reading and the appending — through
//! the filesystem port — are the runner's, whose egress log these files are.

use std::fmt::Write as _;
use std::path::Path;

use tddy_sandbox_api::api::{
    SANDBOX_EXEC_STDERR_LOG, SANDBOX_EXEC_STDOUT_LOG, SANDBOX_RUNNER_FAILURE, SANDBOX_RUNNER_LOG,
    SANDBOX_SPAWN_MANIFEST,
};

/// Read all known sandbox egress logs into one string for error messages / test output.
///
/// `fs` is the filesystem port it goes through.
pub fn format_egress_logs_on(fs: &dyn tddy_fs_contract::Fs, egress_dir: &Path) -> String {
    format_sandbox_diagnostics_on(fs, egress_dir, None)
}

/// Like [`format_egress_logs_on`] but also includes `sandbox-runner.boot.log` under `project_root`.
///
/// `fs` is the filesystem port it goes through.
pub fn format_sandbox_diagnostics_on(
    fs: &dyn tddy_fs_contract::Fs,
    egress_dir: &Path,
    project_root: Option<&Path>,
) -> String {
    let mut out = String::new();
    for name in [
        SANDBOX_SPAWN_MANIFEST,
        SANDBOX_EXEC_STDERR_LOG,
        SANDBOX_EXEC_STDOUT_LOG,
        SANDBOX_RUNNER_LOG,
        SANDBOX_RUNNER_FAILURE,
    ] {
        append_log_section(fs, &mut out, &egress_dir.join(name), name);
    }
    if let Some(root) = project_root {
        append_log_section(
            fs,
            &mut out,
            &root.join("sandbox-runner.boot.log"),
            "sandbox-runner.boot.log",
        );
    }
    if out.is_empty() {
        out.push_str("(no sandbox egress logs found)\n");
    }
    out
}

fn append_log_section(fs: &dyn tddy_fs_contract::Fs, out: &mut String, path: &Path, name: &str) {
    if !fs.exists(path) {
        return;
    }
    let body = fs
        .read_to_string(path)
        .unwrap_or_else(|e| format!("<read error: {e}>"));
    let _ = writeln!(out, "--- {name} ({}) ---\n{body}", path.display());
}

/// Append one line to an egress log file (creates parent dirs if needed).
///
/// `fs` is the filesystem port it goes through.
pub fn append_line_on(
    fs: &dyn tddy_fs_contract::Fs,
    log_path: &Path,
    line: &str,
) -> std::io::Result<()> {
    if let Some(parent) = log_path.parent() {
        fs.create_dir_all(parent)?;
    }
    // One append of the line and its terminator together, where the two `write_all`s this
    // replaces could be split by another writer's line.
    if line.ends_with('\n') {
        fs.append(log_path, line.as_bytes())
    } else {
        fs.append(log_path, format!("{line}\n").as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tddy_sandbox_api::api::egress_log_path;

    #[test]
    fn append_line_creates_log_under_egress_dir() {
        // Given
        let dir = tempfile::tempdir().unwrap();
        let log_path = egress_log_path(dir.path(), SANDBOX_RUNNER_LOG);

        // When
        append_line_on(
            &tddy_fs_testing::DiskFs,
            &log_path,
            "sandbox-runner started",
        )
        .expect("append must succeed");

        // Then
        let body = std::fs::read_to_string(&log_path).expect("log file must exist");
        assert!(body.contains("sandbox-runner started"));
    }
}
