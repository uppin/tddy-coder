//! A recipe's session-artifact manifest, and the port that finds one by recipe name.

use std::collections::BTreeMap;
use std::sync::Arc;

use tddy_fs_contract::Fs;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;

/// Basename of the persisted code-discovery artifact under `session_dir/artifacts/`.
pub const EXPLORATION_BASENAME: &str = "exploration.md";

/// Filenames and keys for session artifacts for a workflow recipe (TDD, bug-fix, …).
pub trait SessionArtifactManifest: Send + Sync {
    fn known_artifacts(&self) -> &[(&'static str, &'static str)];

    fn default_artifacts(&self) -> BTreeMap<String, String>;

    /// Basename of the primary human-edited session document (e.g. PRD) under `session_dir/artifacts/`, if any.
    fn primary_document_basename(&self) -> Option<String> {
        self.default_artifacts().get("prd").cloned().or_else(|| {
            self.known_artifacts()
                .iter()
                .find(|(k, _)| *k == "prd")
                .map(|(_, name)| (*name).to_string())
        })
    }

    fn context_header_filenames(&self) -> Vec<&'static str> {
        self.known_artifacts()
            .iter()
            .map(|(_, name)| *name)
            .collect()
    }

    /// Human, one-line explanation per artifact key (for surfacing docs as context). Empty by default.
    fn artifact_doc_descriptions(&self) -> BTreeMap<&'static str, &'static str> {
        BTreeMap::new()
    }
}

/// The manifest of each recipe, by its name.
pub trait SessionArtifactManifests: Send + Sync {
    /// The manifest of `recipe_name`. `Err` is the unknown-recipe message.
    fn manifest_of(
        &self,
        git: &GitProgram,
        plumbing: Arc<dyn GitPlumbing>,
        recipe_name: &str,
        fs: Arc<dyn Fs>,
    ) -> Result<Arc<dyn SessionArtifactManifest>, String>;
}
