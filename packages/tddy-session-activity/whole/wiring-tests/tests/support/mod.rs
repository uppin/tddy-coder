//! What the session-list suites share.

use std::path::Path;

use tddy_session_files_api::api::context_docs::{ContextDoc, SessionContextDocs};

/// No context docs: the enrichment under test here is the workflow half, and the
/// context-doc half is exercised against the real listing in
/// `tddy-session-files/whole/wiring-tests`.
pub struct NoContextDocs;

impl SessionContextDocs for NoContextDocs {
    fn context_docs_for_session(&self, _recipe_name: &str, _session_dir: &Path) -> Vec<ContextDoc> {
        Vec::new()
    }
}
