//! Helpers letting recipe plugins declare cacheable inputs/outputs in open config.

use serde::Deserialize;

use crate::api::error::BuildError;
use crate::api::proto::{FileSet, OutputDecl, OutputKind};

/// A declared output in a plugin's open config: `{ path, kind }` where `kind` is
/// `file` (default) or `directory`/`dir`. Paths are repo-root-relative.
#[derive(Debug, Clone, Deserialize)]
pub struct OutputSpec {
    pub path: String,
    #[serde(default = "default_output_kind")]
    pub kind: String,
}

fn default_output_kind() -> String {
    "file".to_string()
}

/// Wrap `srcs` glob patterns into a single input [`FileSet`] rooted at `root`
/// (repo-root-relative; empty = repo root). Returns empty when there are no srcs.
pub fn srcs_to_inputs(srcs: &[String], root: &str) -> Vec<FileSet> {
    if srcs.is_empty() {
        return Vec::new();
    }
    vec![FileSet {
        include: srcs.to_vec(),
        exclude: Vec::new(),
        root: root.to_string(),
    }]
}

/// Convert declared [`OutputSpec`]s into proto [`OutputDecl`]s, validating `kind`.
pub fn outputs_to_decls(outputs: &[OutputSpec]) -> Result<Vec<OutputDecl>, BuildError> {
    outputs
        .iter()
        .map(|o| {
            let kind = match o.kind.as_str() {
                "file" => OutputKind::File,
                "directory" | "dir" => OutputKind::Directory,
                other => {
                    return Err(BuildError::Manifest(format!(
                        "invalid output kind {other:?} (expected file|directory)"
                    )))
                }
            };
            Ok(OutputDecl {
                path: o.path.clone(),
                kind: kind as i32,
            })
        })
        .collect()
}
