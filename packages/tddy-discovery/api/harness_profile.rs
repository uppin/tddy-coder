//! Harness profiles: agent definitions that run a coding harness on a provider account.
//!
//! A profile lives beside the OpenAI-loop definitions in `<tddyhome>/agents/*.yaml`, told apart by
//! its `harness:` key:
//!
//! ```yaml
//! name: claude-on-meta
//! label: Claude Code · Meta Wonder
//! harness: claude-cli          # claude, claude-acp, codex, codex-acp, opencode, claude-cli, opencode-cli, muse-cli
//! provider_account: meta-hackathon   # an account id or label in the starting person's vault
//! model: muse-wonder-1.0
//! ```
//!
//! It is its own type rather than a field on
//! [`crate::api::agent_def::SpecializedAgentDef`]: that def is an endpoint (`base_url` is
//! required), and a profile is a harness pointed at an account. A profile carrying `base_url` or
//! `api_key` is refused at load.
//!
//! The parsing here is of **text already read**: [`parse_harness_profile`] and
//! [`names_a_harness`] classify one YAML document. Reading the directory is the implementation's
//! (`load_harness_profiles_on`).

use serde::{Deserialize, Serialize};

/// One harness profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarnessProfile {
    pub name: String,
    #[serde(default)]
    pub label: Option<String>,
    /// A tool-session agent id or a CLI session type.
    pub harness: String,
    /// The provider account, by id or label, in the starting person's vault. Absent (empty) runs
    /// the harness on its own vendor.
    #[serde(default)]
    pub provider_account: String,
    pub model: String,
}

/// Parse one profile, refusing a document that is not one, or one that also names an endpoint.
pub fn parse_harness_profile(yaml: &str) -> Result<HarnessProfile, String> {
    if !names_a_harness(yaml)? {
        return Err("not a harness profile: it has no `harness:` key".to_string());
    }
    serde_yaml::from_str(yaml).map_err(|e| e.to_string())
}

/// Whether `yaml` carries a `harness:` key. A document that is not YAML at all is an error, not a
/// `false`: a profile with a syntax error must not be taken for an OpenAI-loop definition.
pub fn names_a_harness(yaml: &str) -> Result<bool, String> {
    let document: serde_yaml::Value = serde_yaml::from_str(yaml).map_err(|e| e.to_string())?;
    Ok(document.get("harness").is_some())
}

/// The agent-list rows (`id`, `label`) profiles add: the profile's name, and its label or name.
#[must_use]
pub fn harness_profile_rows(profiles: &[HarnessProfile]) -> Vec<(String, String)> {
    profiles
        .iter()
        .map(|profile| {
            let label = profile.label.as_deref().unwrap_or(&profile.name);
            (profile.name.clone(), label.to_string())
        })
        .collect()
}

/// Why a [`HarnessProfileSource`] refused to serve a start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessProfileSourceError {
    /// No source is wired into this host. A start must not resolve its `agent` against a
    /// made-up answer (an empty list reads as "this name is no profile"), so the port refuses
    /// instead: install the canonical reader with the host's `with_harness_profiles`.
    NotWired,
}

impl std::fmt::Display for HarnessProfileSourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotWired => write!(
                f,
                "no HarnessProfileSource is wired into this host: install it with \
                 `with_harness_profiles`"
            ),
        }
    }
}

impl std::error::Error for HarnessProfileSourceError {}

/// Where a caller's harness profiles come from: the `<tddyhome>/agents` directory read and
/// parsed. A session start resolves the profile its `agent` names through this port instead of
/// this crate's implementation, so its edge to it is the interface alone.
///
/// [`DirectoryHarnessProfiles`] is the canonical source — the same read every caller must agree
/// on, defined here so a caller (and its tests) can hold the real reading without depending on
/// the implementation. A different source is a caller's own to define.
pub trait HarnessProfileSource: Send + Sync {
    /// Every profile in `dir`, by file; a file that is not a profile (no `harness:` key) is
    /// skipped silently, and a malformed profile is skipped with a warning naming it.
    fn load_profiles_on(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        dir: &std::path::Path,
    ) -> Result<Vec<HarnessProfile>, HarnessProfileSourceError> {
        Ok(directory_harness_profiles(fs, dir))
    }
}

/// The canonical [`HarnessProfileSource`]: the `<tddyhome>/agents` directory read through the
/// filesystem port, the profiles among its files parsed by [`parse_harness_profile`].
pub struct DirectoryHarnessProfiles;

impl HarnessProfileSource for DirectoryHarnessProfiles {}

impl DirectoryHarnessProfiles {
    /// The canonical read itself, which never refuses: a per-file problem is skipped with a
    /// warning, and only an unwired source has anything else to say.
    #[must_use]
    pub fn profiles_in(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        dir: &std::path::Path,
    ) -> Vec<HarnessProfile> {
        directory_harness_profiles(fs, dir)
    }
}

/// The unwired [`HarnessProfileSource`]: refuses a start instead of answering it. An unwired
/// host must not run a start whose `agent` would resolve against a made-up answer — an empty
/// list reads exactly like "this name is no profile", and the start would run as sent. Every
/// real daemon installs the canonical reader with its `with_harness_profiles`.
pub struct NoHarnessProfiles;

impl HarnessProfileSource for NoHarnessProfiles {
    fn load_profiles_on(
        &self,
        _fs: &dyn tddy_fs_contract::Fs,
        _dir: &std::path::Path,
    ) -> Result<Vec<HarnessProfile>, HarnessProfileSourceError> {
        Err(HarnessProfileSourceError::NotWired)
    }
}

/// Every harness profile in `dir`, by file; a file that is not a profile (no `harness:` key) is
/// skipped silently, and a malformed profile is skipped with a warning naming it.
fn directory_harness_profiles(
    fs: &dyn tddy_fs_contract::Fs,
    dir: &std::path::Path,
) -> Vec<HarnessProfile> {
    let entries = match fs.read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut paths: Vec<std::path::PathBuf> = entries
        .into_iter()
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("yaml"))
        .collect();
    paths.sort();

    let mut profiles = Vec::new();
    for path in paths {
        let contents = match fs.read_to_string(&path) {
            Ok(contents) => contents,
            Err(e) => {
                log::warn!("harness_profile: failed to read {}: {e}", path.display());
                continue;
            }
        };
        match names_a_harness(&contents) {
            Ok(true) => {}
            // An OpenAI-loop definition: the agent-def source reads it.
            Ok(false) => continue,
            Err(e) => {
                log::warn!("harness_profile: failed to parse {}: {e}", path.display());
                continue;
            }
        }
        match parse_harness_profile(&contents) {
            Ok(profile) => profiles.push(profile),
            Err(e) => log::warn!("harness_profile: failed to parse {}: {e}", path.display()),
        }
    }
    profiles
}
