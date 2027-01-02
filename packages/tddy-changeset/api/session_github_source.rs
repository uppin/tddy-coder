//! Where a session takes its GitHub identity from, when its start said so explicitly.
//!
//! Stored as `github-source.yaml` beside `.session.yaml`, not inside it:
//!
//! - `.session.yaml` is `deny_unknown_fields`, so a new key there would make every daemon that
//!   predates it unable to read the session at all;
//! - for a tool session `.session.yaml` is written by the child, while this is the daemon's to
//!   write, before the child exists.
//!
//! Only a start that **named** a source (one forwarded by a peer that knows the project as Local
//! gh) writes the file. A session without it re-reads its host's project setting when it resumes,
//! exactly as an account assignment is re-read. See docs/ft/daemon/github-identity.md.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// The file this module reads and writes, inside a session directory.
pub const SESSION_GITHUB_SOURCE_FILENAME: &str = "github-source.yaml";

/// Where a session takes its GitHub identity from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionGithubSource {
    /// The account the project assigns, from the signed-in person's credential vault.
    Vault,
    /// The host's own GitHub CLI login, as the session's OS user.
    LocalGh,
}

/// Record `source` for the session in `session_dir`, replacing any earlier record.
pub fn write_session_github_source_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    source: SessionGithubSource,
) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
    let yaml = serde_yaml::to_string(&source).map_err(|e| {
        tddy_session_store_api::api::error::WorkflowError::WriteFailed(format!(
            "{SESSION_GITHUB_SOURCE_FILENAME}: {e}"
        ))
    })?;
    fs.write(
        &session_dir.join(SESSION_GITHUB_SOURCE_FILENAME),
        yaml.as_bytes(),
    )
    .map_err(|e| {
        tddy_session_store_api::api::error::WorkflowError::WriteFailed(format!(
            "{SESSION_GITHUB_SOURCE_FILENAME}: {e}"
        ))
    })
}

/// The source recorded for the session in `session_dir`; `None` when its start named none.
pub fn read_session_github_source_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Result<Option<SessionGithubSource>, tddy_session_store_api::api::error::WorkflowError> {
    let path = session_dir.join(SESSION_GITHUB_SOURCE_FILENAME);
    let contents = match fs.read_to_string(&path) {
        Ok(contents) => contents,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(
                tddy_session_store_api::api::error::WorkflowError::ChangesetInvalid(format!(
                    "{}: {e}",
                    path.display()
                )),
            )
        }
    };
    serde_yaml::from_str(&contents).map(Some).map_err(|e| {
        tddy_session_store_api::api::error::WorkflowError::ChangesetInvalid(format!(
            "{}: {e}",
            path.display()
        ))
    })
}
