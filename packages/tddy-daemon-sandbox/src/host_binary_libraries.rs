//! What this host's loader reads to start a binary: the [`BinaryLibraries`] the daemon's jail plans
//! are lowered with.

use std::path::{Path, PathBuf};
use std::process::Command;

use tddy_sandbox_recipes::BinaryLibraries;

/// This host's loader view: `otool -L` on macOS. Elsewhere none — the cgroups backend mounts the
/// system library directories with its baseline reads. The directories are canonicalized through
/// the port it is built over.
#[derive(Debug, Clone)]
pub(crate) struct HostBinaryLibraries(pub(crate) std::sync::Arc<dyn tddy_fs_contract::Fs>);

impl BinaryLibraries for HostBinaryLibraries {
    fn loader_read_dirs(&self, binary: &Path) -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        for library in linked_libraries(binary) {
            let Some(parent) = library.parent() else {
                continue;
            };
            push_unique(&mut dirs, parent.to_path_buf());
            if let Some(anchor) = nearest_canonical_ancestor(&*self.0, parent) {
                push_unique(&mut dirs, anchor);
            }
        }
        dirs
    }
}

/// The absolute library paths `otool -L` reports for `binary`. Empty where `otool` is absent or
/// fails, which is every host but macOS.
fn linked_libraries(binary: &Path) -> Vec<PathBuf> {
    let Ok(output) = Command::new("otool").arg("-L").arg(binary).output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .filter(|lib| lib.starts_with('/'))
        .map(PathBuf::from)
        .collect()
}

/// The first of `dir` and its ancestors that is its own canonical form, never `/`.
///
/// Homebrew reports a library through `<prefix>/opt/<formula>`, a symlink into `Cellar`. A grant on
/// that path is rewritten to its canonical form, so it never authorises the walk that reaches it.
/// Walking up to the first directory that is its own canonical form gives a path the renderer
/// leaves alone.
fn nearest_canonical_ancestor(fs: &dyn tddy_fs_contract::Fs, dir: &Path) -> Option<PathBuf> {
    dir.ancestors()
        .take_while(|ancestor| *ancestor != Path::new("/"))
        .find(|ancestor| {
            fs.canonicalize(ancestor)
                .is_ok_and(|real| real == *ancestor)
        })
        .map(Path::to_path_buf)
}

/// Append `dir` unless it is already listed.
fn push_unique(dirs: &mut Vec<PathBuf>, dir: PathBuf) {
    if !dirs.contains(&dir) {
        dirs.push(dir);
    }
}
