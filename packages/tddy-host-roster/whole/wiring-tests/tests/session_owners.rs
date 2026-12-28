//! Who a session's roster belongs to: `ConfiguredSessionOwners` scans the configured OS users'
//! sessions dirs, so the `host` activities reach their owner without any roster call having
//! happened — including a lifecycle task's ending delivered after a restart.
//!
//! A wiring test, not a `tddy-host-roster` test of its own: the label comes from the shared rule
//! (the `SessionLabels` port the daemon wires), whose implementation is the activity handling's —
//! a deep module's implementation this crate's own tests may not name.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-activities.md

use std::path::PathBuf;
use std::sync::Arc;

use tddy_core::session_metadata::{write_session_metadata_on, SessionMetadata};
use tddy_host_roster::activity::SessionOwners;
use tddy_host_roster::ConfiguredSessionOwners;
use tddy_session_activity::session_notification_publishing::SessionLabelRule;

const ORCHESTRATOR: &str = "orchestrator-1";

/// A data dir holding each OS user's sessions base (`<dir>/<os_user>/sessions/<id>`), with the
/// users source and the base resolver the daemon's wiring builds from its config.
struct TheOwners {
    data_dir: tempfile::TempDir,
    /// The configured OS users, in configuration order — the scan follows it.
    users: Vec<String>,
    /// The sessions base of each OS user; an unlisted one resolves to none.
    bases: Vec<(&'static str, PathBuf)>,
}

impl TheOwners {
    fn with_users(users: &[&str]) -> Self {
        Self {
            data_dir: tempfile::tempdir().expect("tempdir"),
            users: users.iter().map(|user| user.to_string()).collect(),
            bases: Vec::new(),
        }
    }

    /// `os_user` holds `session_id`: its session dir exists, with a `.session.yaml` naming
    /// `display_name` when one is given and no metadata file when none is.
    fn holding(
        mut self,
        os_user: &'static str,
        session_id: &str,
        display_name: Option<&str>,
    ) -> Self {
        let dir = self
            .data_dir
            .path()
            .join(os_user)
            .join("sessions")
            .join(session_id);
        std::fs::create_dir_all(&dir).expect("the session dir");
        if let Some(display_name) = display_name {
            write_session_metadata_on(
                &tddy_fs_testing::DiskFs,
                &dir,
                &a_session_metadata(session_id, display_name),
            )
            .expect("the session's .session.yaml");
        }
        self.bases.push((os_user, self.base_of(os_user)));
        self
    }

    fn base_of(&self, os_user: &str) -> PathBuf {
        self.data_dir.path().join(os_user)
    }

    fn owners(&self) -> ConfiguredSessionOwners {
        let users = self.users.clone();
        let bases = self.bases.clone();
        let fs = tddy_fs_testing::disk_fs();
        ConfiguredSessionOwners::new(
            tddy_fs_testing::disk_fs(),
            Arc::new(move || users.clone()),
            Arc::new(move |os_user: &str| {
                bases
                    .iter()
                    .find(|(user, _)| *user == os_user)
                    .map(|(_, base)| base.clone())
            }),
            // The shared label rule as the daemon wires it: from the disk, no coding agents asked.
            Arc::new(SessionLabelRule::new(fs, None)),
        )
    }
}

/// A session's `.session.yaml` as the session lifecycle writes it, naming `display_name`.
fn a_session_metadata(session_id: &str, display_name: &str) -> SessionMetadata {
    SessionMetadata {
        owner_subject: None,
        display_name: Some(display_name.to_string()),
        effort: None,
        session_id: session_id.to_string(),
        project_id: "orchestrator".to_string(),
        created_at: "2026-12-06T10:00:00Z".to_string(),
        updated_at: "2026-12-06T10:00:00Z".to_string(),
        status: "active".to_string(),
        repo_path: Some("/home/ada/orchestrator".to_string()),
        pid: Some(4242),
        tool: None,
        livekit_room: None,
        pending_elicitation: false,
        previous_session_id: None,
        session_type: Some("claude-cli".to_string()),
        model: None,
        cursor_chat_id: None,
        harness_resume_token: None,
        activity_status: Some("Running".to_string()),
        hook_token: None,
        sandbox: None,
        agent: None,
        recipe: None,
        agents: Vec::new(),
        agents_rev: 0,
        legacy_specialized_agents: Vec::new(),
        codebase_daemon_instance_id: None,
        codebase_session_id: None,
        agent_daemon_instance_id: None,
        agent_session_id: None,
        ssh_config_host: None,
        target: None,
        managed_codebase: false,
        session_role: None,
        tmux_session: None,
        orchestration_mark: None,
        agent_conversations: Vec::new(),
    }
}

#[test]
fn the_os_user_whose_sessions_dir_holds_the_session_owns_it() {
    // Given — ada and bob configured, only bob holding the session
    let owners = TheOwners::with_users(&["ada", "bob"]).holding(
        "bob",
        ORCHESTRATOR,
        Some("Orchestrator build"),
    );

    // When
    let owner = owners.owners().owner_of(ORCHESTRATOR);

    // Then — the session's display label comes from its `.session.yaml`, the shared rule
    assert_eq!(
        owner,
        Some(("bob".to_string(), "Orchestrator build".to_string()))
    );
}

#[test]
fn a_session_no_configured_user_holds_delivers_to_nobody() {
    // Given — ada and bob configured, neither holding the session
    let owners = TheOwners::with_users(&["ada", "bob"]);

    // When
    let owner = owners.owners().owner_of(ORCHESTRATOR);

    // Then — an unresolvable session delivers to nobody, never guessed
    assert_eq!(owner, None);
}

#[test]
fn the_first_configured_user_holding_the_session_owns_it() {
    // Given — ada and bob configured, both holding a session of the same id
    let owners = TheOwners::with_users(&["ada", "bob"])
        .holding("ada", ORCHESTRATOR, Some("Ada build"))
        .holding("bob", ORCHESTRATOR, Some("Bob build"));

    // When
    let owner = owners.owners().owner_of(ORCHESTRATOR);

    // Then — configuration order decides, as every other session-dir lookup does
    assert_eq!(owner, Some(("ada".to_string(), "Ada build".to_string())));
}

#[test]
fn a_user_without_a_sessions_base_is_skipped_and_a_later_user_answers() {
    // Given — ada configured but holding no sessions base, bob holding the session
    let owners =
        TheOwners::with_users(&["ada", "bob"]).holding("bob", ORCHESTRATOR, Some("Bob build"));

    // When
    let owner = owners.owners().owner_of(ORCHESTRATOR);

    // Then
    assert_eq!(owner, Some(("bob".to_string(), "Bob build".to_string())));
}

#[test]
fn a_session_held_without_metadata_is_owned_and_named_by_its_short_id() {
    // Given — ada holds the session, whose dir carries no readable `.session.yaml`
    let owners = TheOwners::with_users(&["ada"]).holding("ada", ORCHESTRATOR, None);

    // When
    let owner = owners.owners().owner_of(ORCHESTRATOR);

    // Then — ownership stands (the directory proves it); the label falls to the short session id
    assert_eq!(owner, Some(("ada".to_string(), "orchestr".to_string())));
}

#[test]
fn a_session_held_only_by_the_filesystem_port_is_owned() {
    // Given — ada's session dir exists in the port's filesystem, not on the real disk
    let fs = tddy_fs_testing::mem_fs();
    fs.create_dir_all(&std::path::Path::new("/in-memory/ada/sessions").join(ORCHESTRATOR))
        .expect("the session dir");
    let owners = ConfiguredSessionOwners::new(
        fs.clone(),
        Arc::new(|| vec!["ada".to_string()]),
        Arc::new(|os_user: &str| Some(PathBuf::from("/in-memory").join(os_user))),
        Arc::new(SessionLabelRule::new(fs, None)),
    );

    // When
    let owner = owners.owner_of(ORCHESTRATOR);

    // Then
    assert_eq!(owner, Some(("ada".to_string(), "orchestr".to_string())));
}
