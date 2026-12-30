//! Renaming a recorded session, as a port. `tddy-changeset` implements it over the session's record.

use std::path::Path;

use tddy_changeset_format::session_display_name::DisplayNameError;
use tddy_session_store_api::api::error::WorkflowError;

/// Why a rename recorded nothing.
#[derive(Debug, thiserror::Error)]
pub enum RenameSessionError {
    #[error(transparent)]
    Invalid(#[from] DisplayNameError),
    #[error("cannot read the session's record: {0}")]
    Unreadable(WorkflowError),
    #[error("cannot record the session's name: {0}")]
    Unwritable(WorkflowError),
}

/// Names the sessions recorded on this host.
pub trait SessionNames: Send + Sync {
    /// Record `raw`, normalised, as the name of the session in `session_dir`, or clear its name
    /// when `raw` is empty; the name as recorded.
    fn rename(&self, session_dir: &Path, raw: &str) -> Result<Option<String>, RenameSessionError>;
}
