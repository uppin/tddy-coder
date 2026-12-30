//! Load and parse one action manifest file: the manifest type is the store's interface
//! ([`tddy_session_store_api::api::session_actions::ActionManifest`]).

use std::path::Path;

use log::{debug, info};

pub use tddy_session_store_api::api::session_actions::ActionManifest;
use tddy_session_store_api::api::session_actions::SessionActionsError;

/// Load and deserialize one manifest file.
///
/// `fs` is the filesystem port it goes through.
pub fn parse_action_manifest_file_on(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
) -> Result<ActionManifest, SessionActionsError> {
    debug!(
        target: "tddy_core::session_actions::manifest",
        "parse_action_manifest_file: path={}",
        path.display()
    );
    let text = fs.read_to_string(path)?;
    parse_action_manifest_yaml(&text).inspect(|m| {
        info!(
            target: "tddy_core::session_actions::manifest",
            "loaded manifest id={} version={} path={}",
            m.id,
            m.version,
            path.display()
        );
    })
}

pub fn parse_action_manifest_yaml(text: &str) -> Result<ActionManifest, SessionActionsError> {
    let m: ActionManifest = serde_yaml::from_str(text)?;
    Ok(m)
}
