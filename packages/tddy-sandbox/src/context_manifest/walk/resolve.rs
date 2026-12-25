use crate::context_manifest::links::followed_preamble_target;
use crate::context_manifest::links::{allow_listed_link, ContextLink};
use crate::context_manifest::walk::root_relative;
use std::path::{Path, PathBuf};

/// Where the link at `entry` points, as `(canonical target, root-relative target)`, or `None` when
/// it dangles or resolves outside `root`.
///
/// A missing target is the one error swallowed here: a link pointing at a file the project deleted
/// has no bytes to sync and never had. Every other error — `EACCES`, `ELOOP`, `EIO` — is
/// propagated, because treating it as "skip" would quietly drop a link the project still ships, and
/// a dropped manifest entry is a *delete* in the agent's context directory: a transient error would
/// withdraw guidance with nothing anywhere saying so.
fn resolve_within_root(
    fs: &dyn tddy_fs_contract::Fs,
    entry: &Path,
    root: &Path,
) -> anyhow::Result<Option<(PathBuf, String)>> {
    let target = match fs.canonicalize(entry) {
        Ok(target) => target,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            log::debug!("context_manifest: {entry:?} is a dangling symlink; skipping it");
            return Ok(None);
        }
        Err(e) => {
            log::error!("context_manifest: resolving the symlink {entry:?} failed: {e}");
            return Err(
                anyhow::Error::new(e).context(format!("failed to resolve the symlink {entry:?}"))
            );
        }
    };
    // `None` for a target outside the root, and for the root itself — a link to the whole checkout
    // is not agent configuration.
    let Some(target_rel) = root_relative(&target, root) else {
        log::debug!("context_manifest: {entry:?} resolves outside {root:?}; skipping it");
        return Ok(None);
    };
    Ok(Some((target, target_rel)))
}

/// The link at `entry` (spelled `link_rel`), as `(canonical target, the link)`, or `None` when it
/// must not travel ([`resolve_within_root`], then [`allow_listed_link`]).
pub(super) fn resolve_link(
    fs: &dyn tddy_fs_contract::Fs,
    entry: &Path,
    link_rel: &str,
    root: &Path,
    globs: &[&str],
    guidance_files: &[std::path::PathBuf],
) -> anyhow::Result<Option<(PathBuf, ContextLink)>> {
    let Some((target, target_rel)) = resolve_within_root(fs, entry, root)? else {
        return Ok(None);
    };
    match allow_listed_link(link_rel, &target_rel, globs, guidance_files) {
        Some(link) => Ok(Some((target, link))),
        None => {
            log::debug!(
                "context_manifest: {link_rel} -> {target_rel} reaches a withheld path; skipping it"
            );
            Ok(None)
        }
    }
}

/// The canonical file a symlink at the preamble path `link_rel` is followed to, or `None` when it
/// may not be ([`resolve_within_root`], then [`followed_preamble_target`]) or does not lead to a
/// file — a `CLAUDE.md` that is a directory has no bytes to put the preamble in front of.
pub(super) fn resolve_preamble_link(
    fs: &dyn tddy_fs_contract::Fs,
    entry: &Path,
    link_rel: &str,
    root: &Path,
    globs: &[&str],
    guidance_files: &[std::path::PathBuf],
) -> anyhow::Result<Option<PathBuf>> {
    let Some((target, target_rel)) = resolve_within_root(fs, entry, root)? else {
        return Ok(None);
    };
    if followed_preamble_target(link_rel, &target_rel, globs, guidance_files).is_none() {
        log::debug!(
            "context_manifest: {link_rel} -> {target_rel} is not allow-listed or reaches a \
             withheld path; skipping it"
        );
        return Ok(None);
    }
    // `metadata_follow`, as before: the question stays about the file itself.
    if !matches!(fs.metadata_follow(&target), Ok(m) if m.kind == tddy_fs_contract::FsKind::File) {
        log::debug!("context_manifest: {link_rel} -> {target_rel} is not a file; skipping it");
        return Ok(None);
    }
    Ok(Some(target))
}
