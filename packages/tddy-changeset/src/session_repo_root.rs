use std::path::{Path, PathBuf};
use tddy_changeset_api::api::session_metadata::read_session_metadata_on;
use tddy_changeset_api::api::store::read_changeset_on;

/// The repo root of the session at `session_dir`: the `changeset.yaml` manifest's `repo_path`,
/// else the `.session.yaml` record's — whichever names it.
pub fn repo_root_for_session(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> Option<PathBuf> {
    read_changeset_on(fs, session_dir)
        .ok()
        .and_then(|changeset| changeset.repo_path)
        .or_else(|| read_session_metadata_on(fs, session_dir).ok()?.repo_path)
        .map(PathBuf::from)
}
