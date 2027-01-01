//! Where this daemon finds `tddy-remote-git-repo`.

/// Resolve the `tddy-remote-git-repo` binary the facilitator-provisioning clone drives as its
/// `GIT_SSH_COMMAND`.
///
/// Priority: `CARGO_BIN_EXE_tddy-remote-git-repo` (cargo test) → sibling of `current_exe()` (handles
/// integration tests living in `target/debug/deps/`) → `"tddy-remote-git-repo"` (PATH lookup at
/// runtime; `./install` ships it to `/usr/bin/tddy-remote-git-repo`). Mirrors
/// `tddy_daemon_sandbox::sandbox_session::resolve_tddy_tools_path`.
pub fn resolve_remote_git_repo_path() -> String {
    if let Ok(bin) = std::env::var("CARGO_BIN_EXE_tddy-remote-git-repo") {
        if !bin.trim().is_empty() {
            return bin;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(mut bin_dir) = exe.parent().map(|p| p.to_path_buf()) {
            if bin_dir.file_name().and_then(|n| n.to_str()) == Some("deps") {
                bin_dir.pop();
            }
            let candidate = bin_dir.join("tddy-remote-git-repo");
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
        if let Some(parent) = exe.parent() {
            let sibling = parent.join("tddy-remote-git-repo");
            if sibling.is_file() {
                return sibling.to_string_lossy().into_owned();
            }
        }
    }
    "tddy-remote-git-repo".to_string()
}
