//! Renaming a recorded session.
//!
//! A session has no name of its own until someone gives it one — the web's rename, the
//! `RenameSession` RPC and exec tool, or a start's `display_name`. Until then it is called by its
//! derived label ([`crate::session_label::session_display_label`]); once named, the name is the
//! label everywhere.
//!
//! Stored as `display_name` in `.session.yaml` ([`crate::SessionMetadata`]) and listed as
//! `SessionEntry.display_name`. The rule a requested name is held to is the format library's
//! [`normalize_display_name`].
//!
//! Feature doc: docs/ft/web/session-drawer.md § Session names.

use std::path::Path;
use std::sync::Arc;

use tddy_changeset_format::session_display_name::normalize_display_name;

pub use crate::api::session_names::RenameSessionError;
use crate::api::session_names::SessionNames;

/// The names of the sessions recorded on this host, written through `fs`.
pub struct RecordedSessionNames {
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl SessionNames for RecordedSessionNames {
    fn rename(&self, session_dir: &Path, raw: &str) -> Result<Option<String>, RenameSessionError> {
        rename_session(&*self.fs, session_dir, raw)
    }
}

/// Record `raw`, normalised, as the name of the session in `session_dir`, or clear its name when
/// `raw` is empty; the name as recorded. Every other field of the record is left as it was —
/// `updated_at` included, since naming a session is not activity in it.
pub fn rename_session(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    raw: &str,
) -> Result<Option<String>, RenameSessionError> {
    let display_name = normalize_display_name(raw)?;
    let mut metadata = crate::session_metadata::read_session_metadata_on(fs, session_dir)
        .map_err(RenameSessionError::Unreadable)?;
    metadata.display_name = display_name.clone();
    crate::session_metadata::write_session_metadata_on(fs, session_dir, &metadata)
        .map_err(RenameSessionError::Unwritable)?;
    Ok(display_name)
}
