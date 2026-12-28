//! How one travelling link is written to disk: the two writers the copier and the syncer share.
//!
//! Which links travel, what each may pull in, and how its target is spelled are the rules
//! library's (`tddy-sandbox-rules`): [`allow_listed_link`], [`is_withheld_through_a_link`],
//! [`relative_link_target`]. What stays here is the name-space I/O — creating the symlink and
//! refusing to write through one.

use crate::api::{normalize_context_path, relative_link_target};
use std::path::{Path, PathBuf};

/// Creates the symlink at `link_path` (the on-disk spelling of `link_rel`) pointing at
/// `target_rel`, written relative per [`relative_link_target`].
///
/// Shared by the copier and the syncer so the two write the same link for the same entry.
///
/// `fs` is the filesystem port it goes through.
pub fn create_context_link_on(
    _fs: &dyn tddy_fs_contract::Fs,
    link_path: &Path,
    link_rel: &str,
    target_rel: &str,
) -> std::io::Result<()> {
    let relative = relative_link_target(link_rel, target_rel);
    #[cfg(unix)]
    {
        // `libc::symlink` directly: the port has no link-creation operation, and creating a
        // link is a name-space act, not file content.
        use std::os::unix::ffi::OsStrExt as _;
        let c_target = std::ffi::CString::new(relative.as_os_str().as_bytes()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidFilename, "target contains NUL")
        })?;
        let c_link = std::ffi::CString::new(link_path.as_os_str().as_bytes()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidFilename, "link contains NUL")
        })?;
        if unsafe { libc::symlink(c_target.as_ptr(), c_link.as_ptr()) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        // TODO(agent-context-sync): a context link on a platform without unix symlinks. Nothing
        // here runs off unix today; refused loudly rather than flattened into a copy.
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            format!(
                "cannot create the context link {link_path:?} -> {relative:?} on this platform"
            ),
        ))
    }
}

/// Where to write the entry `rel_path` inside `context_dir`, once every directory above it exists
/// as a **real directory** inside `context_dir` — or `PermissionDenied` when one is a symlink.
///
/// A recreated link sits on the path of a later entry only if the manifest put one beneath a
/// link, which an honest walk never does: it lists a link and never descends it. But a manifest
/// from another host is that host's choice, and string checks alone do not see what the
/// filesystem does. `.claude/a/b -> .claude` makes `.claude/a/b/a/b/a/b/q` physically live in
/// `.claude`, so a link there written as `../../../../../../../t` — counted from its *named*
/// parent — climbs six levels above the context dir, and a file beneath it lands wherever `t`
/// names. `create_dir_all` and `std::fs::write` follow every one of those links.
///
/// So the parent is built one component at a time with `symlink_metadata`, refusing a symlink
/// before anything is created through it, and then its canonical path is required to be
/// `canonical(context_dir)` joined with the logical parent — no component of it a link. Shared by
/// the copier and both of the syncer's writers so none of them writes through a link.
///
/// `fs` is the filesystem port it goes through.
pub fn prepare_context_write_on(
    fs: &dyn tddy_fs_contract::Fs,
    context_dir: &Path,
    rel_path: &str,
) -> std::io::Result<PathBuf> {
    use std::io::{Error, ErrorKind};

    let rel = normalize_context_path(rel_path).ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidInput,
            format!("{rel_path:?} names no path under the context dir"),
        )
    })?;
    fs.create_dir_all(context_dir)?;
    let mut segments: Vec<&str> = rel.split('/').collect();
    segments.pop();
    let mut dir = context_dir.to_path_buf();
    for segment in &segments {
        dir.push(segment);
        // `metadata`, so a link is seen as a link rather than as whatever it points at.
        match fs.metadata(&dir) {
            Ok(metadata) if metadata.kind == tddy_fs_contract::FsKind::Symlink => {
                log::warn!(
                    "context_manifest: refusing to write {rel:?}: {dir:?} above it is a symlink"
                );
                return Err(Error::new(
                    ErrorKind::PermissionDenied,
                    format!("cannot write {rel:?} into the context dir: {dir:?} is a symlink"),
                ));
            }
            Ok(metadata) if metadata.kind == tddy_fs_contract::FsKind::Dir => {}
            Ok(_) => {
                return Err(Error::new(
                    ErrorKind::AlreadyExists,
                    format!(
                        "cannot write {rel:?} into the context dir: {dir:?} is not a directory"
                    ),
                ))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => fs.create_dir_all(&dir)?,
            Err(e) => return Err(e),
        }
    }
    let expected = segments
        .iter()
        .fold(fs.canonicalize(context_dir)?, |path, segment| {
            path.join(segment)
        });
    let actual = fs.canonicalize(&dir)?;
    if actual != expected {
        log::warn!(
            "context_manifest: refusing to write {rel:?}: its parent resolves to {actual:?}, not \
             {expected:?}"
        );
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!("cannot write {rel:?}: its parent directory resolves outside the context dir"),
        ));
    }
    Ok(context_dir.join(&rel))
}
