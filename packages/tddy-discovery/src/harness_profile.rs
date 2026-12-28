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
//! It is its own type rather than a field on [`crate::agent_def::SpecializedAgentDef`]: that def is
//! an endpoint (`base_url` is required), and a profile is a harness pointed at an account. A profile
//! carrying `base_url` or `api_key` is refused at load.
//!
//! The profile values and the parsing of text already read live in the crate's interface
//! ([`crate::api::harness_profile`]), re-exported here; the directory reading is this module's.

use std::path::{Path, PathBuf};

pub use crate::api::harness_profile::{
    harness_profile_rows, names_a_harness, parse_harness_profile, HarnessProfile,
};

/// Every harness profile in `dir`, by file; a file that is not a profile (no `harness:` key) is
/// skipped silently, and a malformed profile is skipped with a warning naming it.
#[must_use]
pub fn load_harness_profiles_on(fs: &dyn tddy_fs_contract::Fs, dir: &Path) -> Vec<HarnessProfile> {
    let entries = match fs.read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut paths: Vec<PathBuf> = entries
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
            // An OpenAI-loop definition: `load_agent_defs_on` reads it.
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
