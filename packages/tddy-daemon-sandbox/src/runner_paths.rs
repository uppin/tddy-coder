//! Where the jail's binaries and read paths are found on the host. Moved out of
//! `sandbox_session.rs` unchanged (`#tab-hardening` 3/4, file length gate); its items are
//! re-exported there, so every path is as before.

use std::path::{Path, PathBuf};

/// Turn a relative `CARGO_BIN_EXE_*` path into an absolute path against the process working
/// directory so callers checking `Path::is_absolute()` or changing working directory still locate
/// the binary. Already-absolute paths pass through unchanged.
fn absolutize_cargo_bin(bin: String) -> String {
    let path = Path::new(&bin);
    if path.is_absolute() {
        return bin;
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(path).to_string_lossy().into_owned())
        .unwrap_or(bin)
}

/// Resolve the `tddy-tools` binary for sandbox MCP and hook wiring.
///
/// Priority: explicit config → `CARGO_BIN_EXE_tddy-tools` (cargo test) → sibling of
/// `current_exe()` (handles integration tests living in `target/debug/deps/`) → `"tddy-tools"`.
pub fn resolve_tddy_tools_path(configured: Option<&str>) -> String {
    if let Some(path) = configured.filter(|s| !s.trim().is_empty()) {
        return path.to_string();
    }
    if let Ok(bin) = std::env::var("CARGO_BIN_EXE_tddy-tools") {
        if !bin.trim().is_empty() {
            return absolutize_cargo_bin(bin);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(mut bin_dir) = exe.parent().map(|p| p.to_path_buf()) {
            if bin_dir.file_name().and_then(|n| n.to_str()) == Some("deps") {
                bin_dir.pop();
            }
            let candidate = bin_dir.join("tddy-tools");
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
        if let Some(parent) = exe.parent() {
            let sibling = parent.join("tddy-tools");
            if sibling.is_file() {
                return sibling.to_string_lossy().into_owned();
            }
        }
    }
    "tddy-tools".to_string()
}

/// Resolve the `tddy-sandbox-runner` binary for in-jail sandbox sessions.
///
/// Priority: `CARGO_BIN_EXE_tddy-sandbox-runner` (cargo test) → sibling of
/// `current_exe()` → `"tddy-sandbox-runner"`.
pub fn resolve_sandbox_runner_path() -> String {
    if let Ok(bin) = std::env::var("CARGO_BIN_EXE_tddy-sandbox-runner") {
        if !bin.trim().is_empty() {
            return absolutize_cargo_bin(bin);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(mut bin_dir) = exe.parent().map(|p| p.to_path_buf()) {
            if bin_dir.file_name().and_then(|n| n.to_str()) == Some("deps") {
                bin_dir.pop();
            }
            let candidate = bin_dir.join("tddy-sandbox-runner");
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
        if let Some(parent) = exe.parent() {
            let sibling = parent.join("tddy-sandbox-runner");
            if sibling.is_file() {
                return sibling.to_string_lossy().into_owned();
            }
        }
    }
    "tddy-sandbox-runner".to_string()
}

/// Detect common toolchain paths for the read allow-list.
#[cfg(target_os = "macos")]
pub fn detect_allow_read_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(dev) = std::process::Command::new("xcode-select")
        .arg("-p")
        .output()
    {
        if dev.status.success() {
            let p = String::from_utf8_lossy(&dev.stdout).trim().to_string();
            push_allow_path(&mut paths, p);
        }
    }
    if let Ok(node_out) = std::process::Command::new("which").arg("node").output() {
        if node_out.status.success() {
            let node = String::from_utf8_lossy(&node_out.stdout).trim().to_string();
            if let Some(parent) = std::path::Path::new(&node).parent() {
                push_allow_path(&mut paths, parent.to_string_lossy().to_string());
            }
        }
    }
    if let Ok(brew) = std::process::Command::new("brew").arg("--prefix").output() {
        if brew.status.success() {
            let p = String::from_utf8_lossy(&brew.stdout).trim().to_string();
            push_allow_path(&mut paths, p);
        }
    }
    if let Ok(sh_out) = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg("command -v sh")
        .output()
    {
        if sh_out.status.success() {
            let sh = String::from_utf8_lossy(&sh_out.stdout).trim().to_string();
            push_allow_path(&mut paths, sh.clone());
            if let Some(parent) = std::path::Path::new(&sh).parent() {
                push_allow_path(&mut paths, parent.to_string_lossy().to_string());
            }
        }
    }
    paths
}

#[cfg(target_os = "macos")]
fn push_allow_path(paths: &mut Vec<PathBuf>, raw: String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return;
    }
    paths.push(PathBuf::from(trimmed));
}

#[cfg(not(target_os = "macos"))]
pub fn detect_allow_read_paths() -> Vec<PathBuf> {
    vec![]
}

fn push_parent_allow_path(paths: &mut Vec<PathBuf>, binary: &str) {
    let path = Path::new(binary);
    if !path.is_absolute() {
        return;
    }
    if let Some(parent) = path.parent() {
        if !paths.iter().any(|existing| existing == parent) {
            paths.push(parent.to_path_buf());
        }
    }
}

/// Paths from `otool -L` needed to load a Mach-O binary inside Seatbelt.
#[cfg(target_os = "macos")]
fn detect_binary_load_paths(binary: &str) -> Vec<PathBuf> {
    let Ok(output) = std::process::Command::new("otool")
        .args(["-L", binary])
        .output()
    else {
        return vec![];
    };
    if !output.status.success() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut paths = Vec::new();
    for line in text.lines().skip(1) {
        let lib = line.split_whitespace().next().unwrap_or("");
        if lib.is_empty() || !lib.starts_with('/') {
            continue;
        }
        let lib_path = Path::new(lib);
        if let Some(parent) = lib_path.parent() {
            if !paths.iter().any(|existing| existing == parent) {
                paths.push(parent.to_path_buf());
            }
        }
    }
    paths
}

#[cfg(not(target_os = "macos"))]
fn detect_binary_load_paths(_binary: &str) -> Vec<PathBuf> {
    vec![]
}

/// Resolve `binary` to its canonical file.
///
/// A bare name still resolves off the working directory: only an absolute path names a file the
/// port can resolve, and the relative branch keeps the `Path` spelling it had.
fn canonical_binary_path(fs: &dyn tddy_fs_contract::Fs, binary: &str) -> Option<PathBuf> {
    let path = Path::new(binary);
    if path.is_absolute() {
        fs.canonicalize(path).ok()
    } else {
        std::env::current_dir().ok()?.join(path).canonicalize().ok()
    }
}

/// Toolchain paths plus the parent dir of the sandbox-runner binary (the argv's first entry). What
/// the process the runner execs needs to read comes from its tool definition, not from its argv.
pub fn build_allow_read_paths(
    fs: &dyn tddy_fs_contract::Fs,
    runner_argv: &[String],
) -> Vec<PathBuf> {
    let mut paths = detect_allow_read_paths();
    if let Some(tool) = runner_argv.first() {
        if let Some(path) = canonical_binary_path(fs, tool) {
            push_parent_allow_path(&mut paths, &path.to_string_lossy());
            paths.extend(detect_binary_load_paths(&path.to_string_lossy()));
        }
    }
    paths
}

/// `path` resolved through the filesystem port when it still exists, else as spelled.
pub(crate) fn canonical_on(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> PathBuf {
    fs.canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Canonicalize a binary path the jail will exec, since its read allow-list is built from the
/// symlink-resolved parent directory. A bare PATH-resolved name has no directory to resolve.
pub(crate) fn canonical_exec(fs: &dyn tddy_fs_contract::Fs, binary: &str) -> String {
    if binary.contains('/') {
        canonical_on(fs, Path::new(binary))
            .to_string_lossy()
            .into_owned()
    } else {
        binary.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolutize_cargo_bin_leaves_an_absolute_path_alone() {
        assert_eq!(
            absolutize_cargo_bin("/usr/local/bin/tddy-tools".to_string()),
            "/usr/local/bin/tddy-tools"
        );
    }

    #[test]
    fn absolutize_cargo_bin_turns_a_relative_path_into_an_absolute_one() {
        let resolved = absolutize_cargo_bin("packages/tddy-tools-cli/tddy-tools-cli".to_string());
        assert!(
            Path::new(&resolved).is_absolute(),
            "expected absolute path, got {resolved}"
        );
        assert!(resolved.ends_with("packages/tddy-tools-cli/tddy-tools-cli"));
    }
}
