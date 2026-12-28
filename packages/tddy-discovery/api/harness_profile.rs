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
