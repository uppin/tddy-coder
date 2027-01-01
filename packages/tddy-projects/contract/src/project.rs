//! A project row as the registry holds it, and the pure rules over one.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Which account a project uses at one provider.
///
/// An account id is minted by the daemon holding the credential and is unique only **within its
/// provider**, so an assignment names both. It is a reference, never a credential: nothing here is
/// secret, and a row that names an account this host has never seen is a legible state rather than
/// a corrupt one — see `tddy_accounts_records::AccountResolution`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountAssignment {
    pub provider: String,
    pub account_id: String,
}

/// One project row stored in `projects.yaml`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectData {
    pub project_id: String,
    pub name: String,
    pub git_url: String,
    pub main_repo_path: String,
    /// Remote-tracking ref used as the integration base for worktrees (`origin/main`, `upstream/main`,
    /// etc.). A stored ref is authoritative; absent (legacy) rows resolve their default live from the
    /// repository — see `effective_integration_base_ref_for_project` in `tddy-projects`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_branch_ref: Option<String>,
    /// Default remote name for the project (`origin`, `upstream`, ...). When unset, the remote is
    /// detected from the main worktree's upstream tracking branch, falling back to `origin` only as
    /// the last resort. See [`super::ProjectStore::effective_remote_name_for_project`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_name: Option<String>,
    /// Per-host (or per-daemon-instance) checkout paths for the same logical `project_id`.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub host_repo_paths: HashMap<String, String>,
    /// Which account this project uses at each provider, at most one per provider. **Absent means
    /// unassigned, and unassigned resolves to nothing** — no caller's own login, no sole account in
    /// the vault. A row written by an older daemon reads as empty, exactly as the three optional
    /// fields above do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<AccountAssignment>,
    /// The project's sessions take their GitHub identity from the host's own GitHub CLI login, as
    /// the session's OS user, instead of from a vault account. A row with this set has no github
    /// entry in `accounts`. Absent reads as `false`, and `false` is never written.
    #[serde(default, skip_serializing_if = "is_false")]
    pub local_gh: bool,
    /// The session this project runs as its main (project-home session) on this host. Absent means
    /// main is not set up; a row written by an older daemon reads that way. The `home_agent` key
    /// such a row may carry is ignored on read and not written back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_session_id: Option<String>,
    /// What a new orchestrator on this host starts with unless the operator changes it in the
    /// composer (`#orchestrators` 11/11). Absent means none saved: every control starts at the
    /// agent's own default. A row written by an older daemon reads that way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orchestrator_defaults: Option<OrchestratorDefaults>,
    /// The project's soft-delete tombstone and last restore, flattened onto the row
    /// (`deleted_at`, `deleted_by`, `restored_at`). Absent keys read as a live project that never
    /// saw either event, so a row an older daemon wrote loads unchanged; a live row writes none.
    #[serde(flatten, default)]
    pub lifecycle: ProjectLifecycle,
}

/// A project row's soft-delete state. Deleting keeps everything the project owns on disk — this
/// tombstone is the only thing that changes — and the newest delete or restore event across the
/// hosts owning a project decides whether the logical project is deleted ([`Self::newest`]).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectLifecycle {
    /// RFC 3339 time the project was soft-deleted. Present = deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
    /// The GitHub user who deleted it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_by: Option<String>,
    /// RFC 3339 time the project was last restored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restored_at: Option<String>,
}

impl ProjectLifecycle {
    /// The lifecycle a `ProjectEntry` carries on the wire, where an empty string means absent.
    pub fn from_wire(deleted_at: &str, deleted_by: &str, restored_at: &str) -> Self {
        let some = |v: &str| (!v.is_empty()).then(|| v.to_string());
        Self {
            deleted_at: some(deleted_at),
            deleted_by: some(deleted_by),
            restored_at: some(restored_at),
        }
    }

    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// When this row's newest event happened: its delete when deleted, else its restore. `None`
    /// for a row that never saw either. An unreadable stamp sorts before every readable one, so it
    /// still beats "never" but loses to any real event.
    fn last_event_at(&self) -> Option<chrono::DateTime<chrono::Utc>> {
        let stamp = if self.is_deleted() {
            self.deleted_at.as_deref()
        } else {
            self.restored_at.as_deref()
        }?;
        Some(
            chrono::DateTime::parse_from_rfc3339(stamp)
                .map(|t| t.with_timezone(&chrono::Utc))
                .unwrap_or(chrono::DateTime::<chrono::Utc>::MIN_UTC),
        )
    }

    /// The lifecycle that wins among one logical project's rows on several hosts: the row with the
    /// newest delete or restore event. Any event beats a row that never saw one; a delete and a
    /// restore at the same instant resolve to deleted, the conservative answer.
    pub fn newest<'a>(rows: impl IntoIterator<Item = &'a ProjectLifecycle>) -> ProjectLifecycle {
        let mut winner: Option<&ProjectLifecycle> = None;
        for row in rows {
            let Some(at) = row.last_event_at() else {
                continue;
            };
            let replaces = match winner.and_then(ProjectLifecycle::last_event_at) {
                None => true,
                Some(best) => at > best || (at == best && row.is_deleted()),
            };
            if replaces {
                winner = Some(row);
            }
        }
        winner.cloned().unwrap_or_default()
    }
}

impl ProjectData {
    pub fn is_deleted(&self) -> bool {
        self.lifecycle.is_deleted()
    }
}

/// The defaults a project's orchestrator composer starts with on one host — saved from the
/// project's settings pane, never sent by the composer itself. Each field absent means "the
/// agent's own default"; an empty string is never stored.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct OrchestratorDefaults {
    /// A model id the agent's catalogue lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// One of the agent's served effort levels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// A provider account the agent runs on, instead of its vendor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_account_id: Option<String>,
    /// Session type of the `project_home_main` agent on this host.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_type: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Refuse new work — a session start, a resume, a project-home tool — on a deleted project,
/// naming it and saying how to bring it back.
pub fn refuse_if_deleted(project: &ProjectData) -> Result<(), tddy_rpc::Status> {
    if !project.is_deleted() {
        return Ok(());
    }
    Err(tddy_rpc::Status::failed_precondition(format!(
        "project {} ({}) is deleted; restore it to use it again",
        project.name, project.project_id
    )))
}
