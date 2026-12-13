//! The one-call target start (#host-launch 3/5): everything a start or resume places
//! on a Coder or SSH target today, carried by one JSON manifest to the host's
//! installed `tddy-start-session` script.
//!
//! The manifest crosses the call's stdin base64-encoded with an explicit length and
//! an end marker: `coder ssh` always allocates a pty, stdin there never sees EOF and
//! `onlcr` rewrites newlines, so a raw JSON stdin would arrive mangled or never end.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tddy_remote_shell::RemoteShell;

/// One file the start places in the worktree: its worktree-relative path and contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    pub path: String,
    pub contents: String,
}

/// Everything one target start needs, as the start script reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchManifest {
    pub session_id: String,
    pub worktree_path: String,
    pub files: Vec<ManifestFile>,
    pub agent_argv: Vec<String>,
    #[serde(default)]
    pub environment: BTreeMap<String, String>,
    /// The SHA-256 the roster caches for the start script; the gate compares it with
    /// the installed hash before any call is made.
    pub expected_script_sha256: String,
}

/// What the start script reports on its last stdout line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchScriptResult {
    pub tmux_session: String,
    pub agent_pid: Option<u32>,
}

/// Why a one-call start did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchStartError {
    /// No script is cached for the host, none is recorded installed, or the two
    /// hashes differ. The message names the explicit `legacy_connect` retry; nothing
    /// fell back on its own.
    ScriptNotReady(String),
    /// The one call ran and failed, in its own words.
    ScriptFailed(String),
    /// The call's answer could not be read as a launch result.
    BadResult(String),
}

impl std::fmt::Display for LaunchStartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ScriptNotReady(why) => write!(f, "{why}"),
            Self::ScriptFailed(why) => write!(f, "the host launch script failed: {why}"),
            Self::BadResult(why) => write!(f, "the host launch script's answer was unreadable: {why}"),
        }
    }
}

impl std::error::Error for LaunchStartError {}

/// `manifest` as it crosses stdin: a `TDDY-MANIFEST <json-bytes> <base64-bytes>` line,
/// the base64 body, and a `TDDY-MANIFEST-END` line.
// TODO(n3): implement frame_manifest
pub fn frame_manifest(_manifest: &LaunchManifest) -> Vec<u8> {
    todo!("n3: implement frame_manifest")
}

/// Read a framed manifest back, tolerating the `\r\n` a pty's `onlcr` makes of `\n`.
// TODO(n3): implement unframe_manifest
pub fn unframe_manifest(_bytes: &[u8]) -> Result<LaunchManifest, LaunchStartError> {
    todo!("n3: implement unframe_manifest")
}

/// Start through the host's installed script: fail before any call when the cached
/// and installed hashes do not both exist and agree, naming `legacy_connect`;
/// otherwise make exactly one remote call and read its result line.
// TODO(n3): implement start_via_launch_script
pub async fn start_via_launch_script(
    _shell: &dyn RemoteShell,
    _manifest: &LaunchManifest,
    _installed_script_sha256: Option<&str>,
) -> Result<LaunchScriptResult, LaunchStartError> {
    todo!("n3: implement start_via_launch_script")
}

/// Resume through the host's installed script: the same gate and one call as
/// [`start_via_launch_script`], with the script's `--resume` mode.
// TODO(n3): implement resume_via_launch_script
pub async fn resume_via_launch_script(
    _shell: &dyn RemoteShell,
    _manifest: &LaunchManifest,
    _installed_script_sha256: Option<&str>,
) -> Result<LaunchScriptResult, LaunchStartError> {
    todo!("n3: implement resume_via_launch_script")
}

/// The previous many-call target launch, as the start flow still runs it. The
/// one-call path adapts nothing of it; `legacy_connect` selects it whole.
#[async_trait::async_trait]
pub trait LegacyTargetLaunch: Send + Sync {
    async fn launch_legacy(
        &self,
        manifest: &LaunchManifest,
    ) -> Result<LaunchScriptResult, LaunchStartError>;
}

/// Launch a target session: through the host's script in one call, or — only when
/// `legacy_connect` was set explicitly by the caller — through the legacy many-call
/// path, which never touches the script.
// TODO(n3): implement launch_target_session
pub async fn launch_target_session(
    _shell: &dyn RemoteShell,
    _manifest: &LaunchManifest,
    _installed_script_sha256: Option<&str>,
    _legacy_connect: bool,
    _legacy: &dyn LegacyTargetLaunch,
) -> Result<LaunchScriptResult, LaunchStartError> {
    todo!("n3: implement launch_target_session")
}
