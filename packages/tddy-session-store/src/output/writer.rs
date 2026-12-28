//! Session files inside a session directory: the `.session` and `.impl-session` id files and the
//! cross-reference injector for artifact markdown.
//!
//! The session-directory layout and its creators live in the interface
//! ([`tddy_session_store_api::api::output`], the creators in `tddy-changeset`).

use crate::error::WorkflowError;
use std::path::Path;

/// Inject a "Related Documents" section with relative links to peer .md files.
///
/// `fs` is the filesystem port it goes through.
pub fn inject_cross_references_on(
    fs: &dyn tddy_fs_contract::Fs,
    content: &str,
    session_dir: &Path,
    self_name: &str,
) -> String {
    let mut peers: Vec<String> = fs
        .read_dir(session_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_string();
            if name.ends_with(".md") && name != self_name {
                Some(format!("[{}](./{})", name, name))
            } else {
                None
            }
        })
        .collect();
    peers.sort();
    if peers.is_empty() {
        return content.to_string();
    }
    let mut out = content.to_string();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("\n## Related Documents\n\n");
    for p in &peers {
        out.push_str(&format!("- {}\n", p));
    }
    out
}

/// Write the session ID to `.session` in the output directory.
///
/// `fs` is the filesystem port it goes through.
pub fn write_session_file_on(
    fs: &dyn tddy_fs_contract::Fs,
    output_dir: &Path,
    session_id: &str,
) -> Result<(), WorkflowError> {
    let session_path = output_dir.join(".session");
    fs.write_atomic(&session_path, session_id.as_bytes(), None)
        .map_err(|e| WorkflowError::WriteFailed(format!("{}: {e}", session_path.display())))?;
    Ok(())
}

/// Read the session ID from `.session` in the plan directory.
///
/// `fs` is the filesystem port it goes through.
pub fn read_session_file_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Result<String, WorkflowError> {
    let session_path = session_dir.join(".session");
    fs.read_to_string(&session_path)
        .map_err(|e| WorkflowError::SessionMissing(e.to_string()))
}

/// Write the implementation session ID to `.impl-session` in the plan directory.
///
/// `fs` is the filesystem port it goes through.
pub fn write_impl_session_file_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    session_id: &str,
) -> Result<(), WorkflowError> {
    let session_path = session_dir.join(".impl-session");
    fs.write_atomic(&session_path, session_id.as_bytes(), None)
        .map_err(|e| WorkflowError::WriteFailed(format!("{}: {e}", session_path.display())))?;
    Ok(())
}

/// Read the implementation session ID from `.impl-session` in the plan directory.
///
/// `fs` is the filesystem port it goes through.
pub fn read_impl_session_file_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Result<String, WorkflowError> {
    let session_path = session_dir.join(".impl-session");
    fs.read_to_string(&session_path)
        .map_err(|e| WorkflowError::SessionMissing(e.to_string()))
}
