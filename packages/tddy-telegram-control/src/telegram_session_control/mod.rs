//! Inbound Telegram control plane for TDD workflow sessions (plan review, elicitation, recipe selection).
//!
//! Bridges Telegram-style commands/callbacks to session directories (`changeset.yaml`) and the same
//! presenter input encodings as the web client. The daemon binary's [`crate::telegram_bot`] module
//! dispatches inbound updates to [`TelegramSessionControlHarness`]; integration tests use a recording [`TelegramSender`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use tddy_changeset_api::api::changeset::{BranchWorktreeIntent, Changeset};
use tddy_changeset_api::api::session_lifecycle::{
    unified_session_dir_path, validate_session_id_segment,
};
use tddy_changeset_api::api::session_metadata::{
    read_session_metadata_on, write_initial_tool_session_metadata_on, write_session_metadata_on,
    InitialToolSessionMetadataOpts, SESSION_METADATA_FILENAME,
};
use tddy_changeset_api::api::store::{read_changeset_on, write_changeset_on};
use tddy_git_api::api::validate_chain_pr_integration_base_ref;
use tddy_session_store_api::api::error::WorkflowError;
use tddy_session_store_api::api::output::SESSIONS_SUBDIR;
use tddy_session_worktree_api::api::session_worktrees::{ChainParent, SessionWorktrees};
use uuid::Uuid;

use crate::active_elicitation::{ActiveElicitationCoordinator, SharedActiveElicitationCoordinator};
use crate::telegram_github_link::TelegramGithubMappingStore;
use crate::telegram_multi_select_shortcuts::{CHOOSE_NONE_CB_PREFIX, CHOOSE_RECOMMENDED_CB_PREFIX};
use crate::telegram_notifier::{
    session_telegram_label, ElicitationMultiSelectMetaCache, ElicitationSelectOptionsCache,
    InlineKeyboardRows, TelegramSender,
};
use crate::telegram_session_subscriber::TelegramDaemonHooks;
use crate::telegram_tracked_session::{
    SharedTelegramTrackedSessionCoordinator, TelegramTrackedSessionCoordinator,
};
use tddy_daemon_kernel_api::api::operator_channel::SharedOperatorChannel;
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_projects_api::api::ProjectData;

use crate::api::{
    BranchOwner, ListedSession, ListedSessionStatus, NoSessionCatalog, PresenterIntent,
    PresenterObserver, ProjectRegistry, SessionCatalog, SessionIdentityPort,
};
use tddy_daemon_kernel_config::livekit_creds::{livekit_creds_from_config, LiveKitCreds};
use tddy_spawn_api::api::session_spawn::{
    SessionSpawnRequest, SessionSpawner, SpawnOptions, SpawnResult,
};

// ---------------------------------------------------------------------------
// Public types (contract under test)
// ---------------------------------------------------------------------------

pub use crate::telegram_session_control::types::*;

mod agent_choices;
mod callback_data;
mod callbacks;
mod chaining_and_listing;
mod cli_spawns;
mod elicitation;
mod pickers;
mod project_refs;
mod session_list_entries;
mod session_start;
mod types;
mod workflow_launch;
mod workflow_spawn;

pub use agent_choices::*;
pub use callbacks::*;
pub use workflow_spawn::*;

// ---------------------------------------------------------------------------
// Harness
// ---------------------------------------------------------------------------

/// Optional bridge so [`TelegramSessionControlHarness::handle_enter_session`] can replay elicitation
/// through a shared [`crate::telegram_notifier::TelegramSessionWatcher`] when `workflow_spawn` has
/// no `telegram_hooks` (integration tests).
#[derive(Default)]
pub struct TelegramElicitationReplayBridge {
    pub config: Option<Arc<DaemonConfig>>,
    pub watcher: Option<Arc<tokio::sync::Mutex<crate::telegram_notifier::TelegramSessionWatcher>>>,
}

/// Session control plane: authorized chats, sessions root, and a [`TelegramSender`] (in-memory in tests, teloxide in production).
pub struct TelegramSessionControlHarness<S: TelegramSender + Send + Sync> {
    allowed_chat_ids: Vec<i64>,
    sessions_base: PathBuf,
    sender: Arc<S>,
    workflow_spawn: Option<Arc<TelegramWorkflowSpawn>>,
    /// When set, [`Self::handle_start_workflow`] requires a linked GitHub identity for `user_id`.
    telegram_github_mapping_path: Option<PathBuf>,
    /// Single active elicitation token per Telegram chat (shared with [`crate::telegram_notifier::TelegramSessionWatcher`] when wired in `main`).
    active_elicitation: SharedActiveElicitationCoordinator,
    /// Telegram-tracked session per chat (Enter session opt-in; shared with notifier when wired in `main`).
    telegram_tracked: SharedTelegramTrackedSessionCoordinator,
    /// When `workflow_spawn` has no [`TelegramDaemonHooks`], tests may install watcher + config here for Enter replay.
    elicitation_replay_bridge: Arc<Mutex<TelegramElicitationReplayBridge>>,
    /// The session rooms this daemon hosts, so **Delete** stops hosting the deleted session's room
    /// before its checkout is removed — the same order `DeleteSession` uses.
    ///
    /// Defaults to [`tddy_daemon_extensions::NoSessionRooms`], which hosts nothing: a harness built
    /// without the daemon's rooms (every test fixture) has none to close, and the call still happens
    /// on one code path rather than on a branch. `main` injects the daemon's own with
    /// [`Self::with_session_rooms`].
    session_rooms: Arc<dyn tddy_daemon_extensions::SessionRooms>,
    /// The host's coding agents: the CLI agents a start offers and each one's models.
    ///
    /// Defaults to [`tddy_coding_agent_specs_api::api::NoCodingAgents`] — a host without coding
    /// agents, whose every CLI start is refused. `main` injects the host's own with
    /// [`Self::with_coding_agents`].
    coding_agents: Arc<dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    /// The daemon's generic session start, which a CLI start goes through.
    ///
    /// Defaults to [`tddy_daemon_extensions::NoSessionStarter`], which refuses every start. `main`
    /// injects the daemon's late-bound one with [`Self::with_session_starter`].
    session_starter: Arc<dyn tddy_daemon_extensions::SessionStarter>,
    /// The processes the daemon holds: which sessions are live (what a listing reads `is_active`
    /// from) and what **Delete** stops.
    ///
    /// Defaults to [`tddy_daemon_kernel_api::api::live_sessions::NoHeldSessions`] — a harness built without
    /// the daemon's managers holds nothing. `main` injects the daemon's own with
    /// [`Self::with_held_sessions`].
    held_sessions: Arc<dyn tddy_daemon_kernel_api::api::live_sessions::HeldSessions>,
    /// The session operations the list, delete and branch-owner paths drive: listing and
    /// enriching sessions, deleting one, and finding a branch's owner.
    ///
    /// Defaults to [`NoSessionCatalog`] — a harness built without the daemon's session
    /// machinery (every test fixture) lists nothing and owns no branch. `main` injects the
    /// daemon's own with [`Self::with_session_catalog`].
    session_catalog: Arc<dyn SessionCatalog>,
    /// The filesystem port session-directory and changeset-marker I/O runs through.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl<S: TelegramSender + Send + Sync> TelegramSessionControlHarness<S> {
    pub fn new(
        allowed_chat_ids: Vec<i64>,
        sessions_base: PathBuf,
        sender: Arc<S>,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self::with_workflow_spawn(allowed_chat_ids, sessions_base, sender, None, None, fs)
    }

    /// Same as [`Self::new`], but workflow start checks [`TelegramGithubMappingStore`] at `path`
    /// so unlinked Telegram users receive an explicit error (PRD).
    pub fn with_telegram_github_link(
        allowed_chat_ids: Vec<i64>,
        sessions_base: PathBuf,
        sender: Arc<S>,
        github_mapping_path: PathBuf,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self::with_workflow_spawn_and_github_mapping(
            allowed_chat_ids,
            sessions_base,
            sender,
            None,
            Some(github_mapping_path),
            None,
            None,
            fs,
        )
    }

    pub fn with_workflow_spawn(
        allowed_chat_ids: Vec<i64>,
        sessions_base: PathBuf,
        sender: Arc<S>,
        workflow_spawn: Option<Arc<TelegramWorkflowSpawn>>,
        shared_elicitation: Option<SharedActiveElicitationCoordinator>,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self::with_workflow_spawn_and_github_mapping(
            allowed_chat_ids,
            sessions_base,
            sender,
            workflow_spawn,
            None,
            shared_elicitation,
            None,
            fs,
        )
    }

    /// Same as [`Self::with_workflow_spawn`], but shares [`TelegramTrackedSessionCoordinator`] with the notifier.
    pub fn with_workflow_spawn_and_telegram_tracked(
        allowed_chat_ids: Vec<i64>,
        sessions_base: PathBuf,
        sender: Arc<S>,
        workflow_spawn: Option<Arc<TelegramWorkflowSpawn>>,
        shared_elicitation: Option<SharedActiveElicitationCoordinator>,
        shared_tracked: Option<SharedTelegramTrackedSessionCoordinator>,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self::with_workflow_spawn_and_github_mapping(
            allowed_chat_ids,
            sessions_base,
            sender,
            workflow_spawn,
            None,
            shared_elicitation,
            shared_tracked,
            fs,
        )
    }

    #[allow(clippy::too_many_arguments)] // The wiring bundles what this harness is built from
    fn with_workflow_spawn_and_github_mapping(
        allowed_chat_ids: Vec<i64>,
        sessions_base: PathBuf,
        sender: Arc<S>,
        workflow_spawn: Option<Arc<TelegramWorkflowSpawn>>,
        telegram_github_mapping_path: Option<PathBuf>,
        shared_elicitation: Option<SharedActiveElicitationCoordinator>,
        shared_tracked: Option<SharedTelegramTrackedSessionCoordinator>,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        log::info!(
            target: "tddy_daemon::telegram_session_control",
            "TelegramSessionControlHarness::with_workflow_spawn: allowed_chats={} sessions_base={} workflow_spawn={} github_mapping={} shared_elicitation={} shared_tracked={}",
            allowed_chat_ids.len(),
            sessions_base.display(),
            workflow_spawn.is_some(),
            telegram_github_mapping_path.is_some(),
            shared_elicitation.is_some(),
            shared_tracked.is_some()
        );
        let active_elicitation = shared_elicitation
            .unwrap_or_else(|| Arc::new(Mutex::new(ActiveElicitationCoordinator::new())));
        let telegram_tracked = shared_tracked
            .unwrap_or_else(|| Arc::new(Mutex::new(TelegramTrackedSessionCoordinator::new())));
        Self {
            allowed_chat_ids,
            sessions_base,
            sender,
            workflow_spawn,
            telegram_github_mapping_path,
            active_elicitation,
            telegram_tracked,
            elicitation_replay_bridge: Arc::new(Mutex::new(
                TelegramElicitationReplayBridge::default(),
            )),
            session_rooms: Arc::new(tddy_daemon_extensions::NoSessionRooms),
            coding_agents: Arc::new(tddy_coding_agent_specs_api::api::NoCodingAgents),
            session_starter: Arc::new(tddy_daemon_extensions::NoSessionStarter),
            held_sessions: Arc::new(tddy_daemon_kernel_api::api::live_sessions::NoHeldSessions),
            session_catalog: Arc::new(NoSessionCatalog),
            fs,
        }
    }

    /// Share the daemon's held processes (builder), so a listing reads a session as active only
    /// while the daemon holds a live agent for it, and **Delete** stops what it holds.
    pub fn with_held_sessions(
        mut self,
        held: Arc<dyn tddy_daemon_kernel_api::api::live_sessions::HeldSessions>,
    ) -> Self {
        self.held_sessions = held;
        self
    }

    /// Share the host's coding agents (builder): the CLI agents a Telegram start offers and the
    /// models of each, read from their specs.
    pub fn with_coding_agents(
        mut self,
        agents: Arc<dyn tddy_coding_agent_specs_api::api::CodingAgents>,
    ) -> Self {
        self.coding_agents = agents;
        self
    }

    /// Share the daemon's session starter (builder), so a Telegram CLI start goes through the same
    /// generic start a web start does.
    pub fn with_session_starter(
        mut self,
        starter: Arc<dyn tddy_daemon_extensions::SessionStarter>,
    ) -> Self {
        self.session_starter = starter;
        self
    }

    /// Share the daemon's session-room registry (builder), so **Delete** closes the room of a
    /// session it deletes instead of leaving it polling a checkout that is being removed.
    pub fn with_session_rooms(
        mut self,
        rooms: Arc<dyn tddy_daemon_extensions::SessionRooms>,
    ) -> Self {
        self.session_rooms = rooms;
        self
    }

    /// Share the daemon's session catalog (builder): the listing, enrichment, deletion and
    /// branch-ownership the session list, **Delete** and the branch-conflict flow drive.
    pub fn with_session_catalog(mut self, catalog: Arc<dyn SessionCatalog>) -> Self {
        self.session_catalog = catalog;
        self
    }

    /// Wire [`TelegramSessionWatcher`] + [`DaemonConfig`] for **Enter session** elicitation replay when
    /// this harness is built without [`TelegramWorkflowSpawn::telegram_hooks`] (e.g. integration tests).
    pub fn connect_telegram_elicitation_replay_bridge(
        &self,
        config: DaemonConfig,
        watcher: Arc<tokio::sync::Mutex<crate::telegram_notifier::TelegramSessionWatcher>>,
    ) {
        let mut b = self
            .elicitation_replay_bridge
            .lock()
            .expect("elicitation_replay_bridge poisoned");
        b.config = Some(Arc::new(config));
        b.watcher = Some(watcher);
        log::info!(
            target: "tddy_daemon::telegram_session_control",
            "connect_telegram_elicitation_replay_bridge: installed"
        );
    }

    async fn maybe_replay_elicitation_after_enter_session(
        &self,
        chat_id: i64,
        session_id: &str,
    ) -> anyhow::Result<()> {
        if let Some(spawn) = &self.workflow_spawn {
            if let Some(hooks) = &spawn.telegram_hooks {
                let mut w = hooks.watcher.lock().await;
                w.replay_telegram_elicitation_after_tracked_enter(
                    &hooks.config,
                    self.sender.as_ref(),
                    chat_id,
                    session_id,
                )
                .await?;
                return Ok(());
            }
        }
        let (cfg_arc, watcher_arc) = {
            let b = self
                .elicitation_replay_bridge
                .lock()
                .expect("elicitation_replay_bridge poisoned");
            (b.config.clone(), b.watcher.clone())
        };
        if let (Some(cfg), Some(w)) = (cfg_arc, watcher_arc) {
            let mut wg = w.lock().await;
            wg.replay_telegram_elicitation_after_tracked_enter(
                cfg.as_ref(),
                self.sender.as_ref(),
                chat_id,
                session_id,
            )
            .await?;
        }
        Ok(())
    }

    pub fn sessions_base(&self) -> &Path {
        &self.sessions_base
    }

    /// Whether `chat_id` is allowed to use session control (matches configured `chat_ids`).
    pub fn is_authorized(&self, chat_id: i64) -> bool {
        self.allowed_chat_ids.contains(&chat_id)
    }

    // -------------------------------------------------------------------------
    // Concurrent elicitation (single active token per Telegram chat) — public contract for tests
    // and future inbound/outbound wiring. Implementations live with the per-chat lease/queue.
    // -------------------------------------------------------------------------

    /// Session id that currently owns the **active** elicitation token for this chat, if any.
    ///
    /// Plain-text follow-ups and commands that target the active session (without an explicit
    /// session key) must resolve through this value.
    pub fn active_elicitation_session_for_chat(&self, chat_id: i64) -> Option<String> {
        match self.active_elicitation.lock() {
            Ok(g) => g.active_session_for_chat(chat_id),
            Err(e) => {
                log::error!(
                    target: "tddy_daemon::telegram_session_control",
                    "active_elicitation_session_for_chat: mutex poisoned: {e}"
                );
                None
            }
        }
    }

    /// Register demand for elicitation UI (same entry point as outbound notifier; used when tests
    /// or future inbound paths seed the queue).
    pub fn register_elicitation_surface_request(&self, chat_id: i64, session_id: String) {
        match self.active_elicitation.lock() {
            Ok(mut g) => g.register_elicitation_surface_request(chat_id, session_id),
            Err(e) => log::error!(
                target: "tddy_daemon::telegram_session_control",
                "register_elicitation_surface_request: mutex poisoned: {e}"
            ),
        }
    }

    /// Whether an inbound `eli:s:` / `eli:o:` callback for `session_id` may be applied under the
    /// single-active elicitation policy for this chat.
    pub fn elicitation_callback_permitted(&self, chat_id: i64, session_id: &str) -> bool {
        match self.active_elicitation.lock() {
            Ok(g) => g.elicitation_callback_permitted(chat_id, session_id),
            Err(e) => {
                log::error!(
                    target: "tddy_daemon::telegram_session_control",
                    "elicitation_callback_permitted: mutex poisoned: {e}"
                );
                false
            }
        }
    }

    /// When `completed_session_id` finishes its elicitation step, advance the queue and return the
    /// next session id that becomes active for `chat_id`, if any.
    pub fn advance_after_elicitation_completion(
        &mut self,
        chat_id: i64,
        completed_session_id: &str,
    ) -> Option<String> {
        match self.active_elicitation.lock() {
            Ok(mut g) => g.advance_after_elicitation_completion(chat_id, completed_session_id),
            Err(e) => {
                log::error!(
                    target: "tddy_daemon::telegram_session_control",
                    "advance_after_elicitation_completion: mutex poisoned: {e}"
                );
                None
            }
        }
    }

    fn ensure_authorized(&self, chat_id: i64) -> anyhow::Result<()> {
        if self.allowed_chat_ids.contains(&chat_id) {
            return Ok(());
        }
        anyhow::bail!(
            "chat_id {} is not authorized for Telegram session control",
            chat_id
        )
    }
}

/// [`read_changeset_routing_snapshot`] through the filesystem port.
pub fn read_changeset_routing_snapshot_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> anyhow::Result<ChangesetRoutingSnapshot> {
    log::debug!(
        target: "tddy_daemon::telegram_session_control",
        "read_changeset_routing_snapshot: {}",
        session_dir.display()
    );
    let path = session_dir.join("changeset.yaml");
    let raw = fs.read_to_string(&path)?;
    let snap: ChangesetRoutingSnapshot = serde_yaml::from_str(&raw)?;
    Ok(snap)
}
