//! Production ports for [`SessionListFeed`]: this host's listing, the peers' listings, and the
//! one-feed-per-OS-user registry `WatchSessions` serves from.
//!
//! The own lister runs the same read-and-enrich `ListSessions` runs
//! ([`read_and_enrich_own_sessions`](crate::session_coordinate_handlers::read_and_enrich_own_sessions)),
//! captured for one OS user at construction. The peer lister asks each eligible peer once per
//! pacing interval with the newest subscribed watcher's token.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tddy_git_exec_contract::GitResolver;
use tddy_host_service_api::api::peer_forwarding::PeerForwarding;

use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_host_service_api::api::peer_routing::PeerRouting;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::{
    ListSessionsRequest, ListSessionsResponse, SessionEntry,
};
use tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests;

use crate::launch_ports::LaunchSessions;
use crate::session_coordinate_handlers::{read_and_enrich_own_sessions, SESSION_SERVICE};
use crate::session_list_feed::{
    FeedPacing, PeerListing, PeerSessionLister, SessionListFeed, SessionLister,
};
use crate::session_list_starts::{spawn_start_nudger, RegistryStartLister, StartLister};

/// This host's sessions for one OS user, as the feed lists them.
pub struct OwnSessionLister {
    git: GitResolver,
    host_git: Arc<dyn tddy_git_api::api::HostGit>,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    session_files: Arc<dyn tddy_session_files_api::api::launch_session_files::LaunchSessionFiles>,
    sessions_base: PathBuf,
    local_daemon_id: String,
    session_agent_inference:
        Arc<tddy_session_agents::session_agent_inference::SessionAgentInferenceStore>,
    agent_activity_hub: Arc<tddy_daemon_kernel::AgentActivityHub>,
    coding_agents: Arc<crate::spec_launch::HostCodingAgents>,
    records: Arc<dyn tddy_session_activity_api::api::session_records::SessionRecords>,
    pull_requests: Arc<dyn SessionPullRequests>,
    os_user: String,
    cli_manager: Arc<tddy_cli_sessions::cli_session_manager::CliSessionManager>,
    sandbox_manager: Arc<tddy_daemon_sandbox::sandbox_session::SandboxSessionManager>,
    tab_jails: Arc<tddy_daemon_sandbox::tab_jails::TabJails>,
    timeout: Duration,
}

#[async_trait::async_trait]
impl SessionLister for OwnSessionLister {
    async fn list_own(&self) -> Result<Vec<SessionEntry>, Status> {
        let live = self
            .cli_manager
            .live_agent_sessions()
            .await
            .union(self.sandbox_manager.live_sessions().await)
            .union(self.tab_jails.live_agent_sessions().await)
            .with_unreachable(self.cli_manager.unreachable_agent_sessions().await);
        let git = (self.git)().map_err(|e| Status::internal(e.to_string()))?;
        read_and_enrich_own_sessions(
            self.session_files
                .context_docs(git, self.host_git.clone(), Arc::clone(&self.fs))?,
            self.sessions_base.clone(),
            self.local_daemon_id.clone(),
            Arc::clone(&self.session_agent_inference),
            Arc::clone(&self.agent_activity_hub),
            Arc::clone(&self.coding_agents),
            Arc::clone(&self.records),
            Arc::clone(&self.pull_requests),
            self.os_user.clone(),
            live,
            self.timeout,
        )
        .await
    }
}

/// Every other connected daemon's sessions for the feed's user, asked with the newest
/// subscribed watcher's token.
pub struct ProductionPeerLister {
    peer_routing: PeerRouting,
    local_daemon_id: String,
    token: Arc<Mutex<String>>,
}

#[async_trait::async_trait]
impl PeerSessionLister for ProductionPeerLister {
    fn peers(&self) -> Vec<String> {
        self.peer_routing
            .eligible_instance_ids()
            .into_iter()
            .filter(|peer| peer != &self.local_daemon_id)
            .collect()
    }

    async fn list_peer(&self, peer: &str, include_starts: bool) -> Result<PeerListing, String> {
        let session_token = self.token.lock().unwrap().clone();
        let answered = self
            .peer_routing
            .rpc_served_by_peer::<_, ListSessionsResponse>(
                SESSION_SERVICE,
                "ListSessions",
                peer,
                &ListSessionsRequest {
                    session_token,
                    include_peers: false,
                    include_starts,
                },
            )
            .await
            .map_err(|status| status.message().to_string())?;
        // `None` names this daemon under another spelling; its sessions are the local ones.
        let Some(listed) = answered else {
            return Ok(PeerListing::default());
        };
        Ok(PeerListing {
            sessions: own_sessions_of(peer, listed.sessions).collect(),
            starts: crate::session_list_starts::own_starts_of(peer, listed.starts).collect(),
        })
    }
}

/// The rows `peer` lists for itself; a row naming any other daemon is not `peer`'s to report
/// (mirrors `peer_session_listing::own_sessions_of`).
fn own_sessions_of(peer: &str, listed: Vec<SessionEntry>) -> impl Iterator<Item = SessionEntry> {
    let peer = peer.to_string();
    listed.into_iter().filter(move |s| {
        let own = s.daemon_instance_id == peer;
        if !own {
            log::debug!(
                "WatchSessions: daemon {peer} listed session {} as on daemon {:?}; dropped",
                s.session_id,
                s.daemon_instance_id
            );
        }
        own
    })
}

/// One [`SessionListFeed`] per OS user, shared by every watcher of that user, plus the newest
/// subscribed watcher's token per user (what the peer lister asks with).
#[derive(Default)]
pub struct SessionListFeeds {
    feeds: Mutex<HashMap<String, Weak<SessionListFeed>>>,
    tokens: Mutex<HashMap<String, Arc<Mutex<String>>>>,
}

impl SessionListFeeds {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The shared token cell for `os_user`, created empty on first use.
    pub fn token_cell(&self, os_user: &str) -> Arc<Mutex<String>> {
        let mut tokens = self.tokens.lock().unwrap();
        Arc::clone(
            tokens
                .entry(os_user.to_string())
                .or_insert_with(|| Arc::new(Mutex::new(String::new()))),
        )
    }

    /// Record `session_token` as the newest subscribed watcher's for `os_user`.
    pub fn record_token(&self, os_user: &str, session_token: &str) {
        let cell = self.token_cell(os_user);
        *cell.lock().unwrap() = session_token.to_string();
    }

    /// The live feed for `os_user`, if one is still held.
    pub fn get(&self, os_user: &str) -> Option<Arc<SessionListFeed>> {
        let mut feeds = self.feeds.lock().unwrap();
        match feeds.get(os_user).and_then(Weak::upgrade) {
            Some(feed) => Some(feed),
            None => {
                feeds.remove(os_user);
                None
            }
        }
    }

    /// The feed for `os_user`, building its listers with `create` (handed the user's token cell)
    /// when none is live. The second return says whether this call created it, so the caller can
    /// wire creation-time nudges once. Every call records `session_token` as the newest.
    pub fn get_or_create_with(
        &self,
        os_user: &str,
        session_token: &str,
        create: impl FnOnce(
            Arc<Mutex<String>>,
        ) -> (
            Arc<dyn SessionLister>,
            Option<Arc<dyn StartLister>>,
            Arc<dyn PeerSessionLister>,
        ),
    ) -> (Arc<SessionListFeed>, bool) {
        self.record_token(os_user, session_token);
        if let Some(feed) = self.get(os_user) {
            return (feed, false);
        }
        let (own, starts, peers) = create(self.token_cell(os_user));
        let feed = match starts {
            Some(starts) => {
                SessionListFeed::new_with_starts(own, starts, peers, FeedPacing::default())
            }
            None => SessionListFeed::new(own, peers, FeedPacing::default()),
        };
        self.feeds
            .lock()
            .unwrap()
            .insert(os_user.to_string(), Arc::downgrade(&feed));
        (feed, true)
    }
}

/// Watch `sessions_dir` and nudge `feed` (debounced 250 ms) while the feed lives: a session
/// directory appearing, changing or going is a list change nobody announced. The watcher is
/// held by the spawned task and dropped with it; a directory that cannot be watched (it does
/// not exist yet) is logged and left to the feed's 30 s fallback.
fn spawn_sessions_dir_watcher(feed: &Arc<SessionListFeed>, sessions_dir: PathBuf) {
    use notify::{RecursiveMode, Watcher as _};

    let weak = Arc::downgrade(feed);
    tokio::spawn(async move {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<()>();
        let mut watcher =
            match notify::recommended_watcher(move |_event: notify::Result<notify::Event>| {
                let _ = tx.send(());
            }) {
                Ok(watcher) => watcher,
                Err(e) => {
                    log::warn!(
                        "WatchSessions: watching {} failed: {e}; relying on the fallback interval",
                        sessions_dir.display()
                    );
                    return;
                }
            };
        if let Err(e) = watcher.watch(&sessions_dir, RecursiveMode::Recursive) {
            log::warn!(
                "WatchSessions: watching {} failed: {e}; relying on the fallback interval",
                sessions_dir.display()
            );
            return;
        }
        while rx.recv().await.is_some() {
            tokio::time::sleep(Duration::from_millis(250)).await;
            while rx.try_recv().is_ok() {}
            let Some(feed) = weak.upgrade() else { return };
            feed.nudge();
        }
    });
}

impl LaunchSessions {
    /// The shared feed for `os_user` on this host's registry, created from this handle's fields
    /// on first use. `session_token` is the newest subscribed watcher's, recorded on every call
    /// for the peer lister to ask with.
    pub fn session_list_feed_for_user(
        &self,
        os_user: &str,
        session_token: &str,
    ) -> Result<(Arc<SessionListFeed>, bool), Status> {
        let sessions_base = self.sessions_base_for_os_user(os_user)?;
        let local_daemon_id = local_instance_id_for_config(&self.config);
        let timeout = self.config.spawn_worker_request_timeout();
        let session_agent_inference = Arc::clone(&self.session_agent_inference);
        let agent_activity_hub = Arc::clone(&self.agent_activity_hub);
        let coding_agents = Arc::clone(&self.coding_agents);
        let records = Arc::clone(&self.session_records);
        let pull_requests = self.host.pull_requests();
        let cli_manager = Arc::clone(&self.cli_manager);
        let sandbox_manager = Arc::clone(&self.sandbox_manager);
        let tab_jails = Arc::clone(&self.tab_jails);
        let fs = self.fs.clone();
        let session_files = Arc::clone(&self.session_files);
        let peer_routing = self.peer_routing.clone();
        let os_user_owned = os_user.to_string();
        let starts: Arc<dyn StartLister> = Arc::new(RegistryStartLister {
            registry: Arc::clone(&self.task_registry),
            os_user: os_user.to_string(),
            daemon_instance_id: local_daemon_id.clone(),
        });
        let sessions_dir = sessions_base.join(tddy_core::output::SESSIONS_SUBDIR);
        let git = Arc::clone(&self.git);
        let host_git = self.host_git()?;
        let (feed, created) =
            self.session_list_feeds
                .get_or_create_with(os_user, session_token, move |token| {
                    let own: Arc<dyn SessionLister> = Arc::new(OwnSessionLister {
                        git,
                        host_git,
                        fs,
                        session_files,
                        sessions_base,
                        local_daemon_id: local_daemon_id.clone(),
                        session_agent_inference,
                        agent_activity_hub,
                        coding_agents,
                        records,
                        pull_requests,
                        os_user: os_user_owned,
                        cli_manager,
                        sandbox_manager,
                        tab_jails,
                        timeout,
                    });
                    let peers: Arc<dyn PeerSessionLister> = Arc::new(ProductionPeerLister {
                        peer_routing,
                        local_daemon_id,
                        token,
                    });
                    (own, Some(starts), peers)
                });
        if created {
            spawn_start_nudger(&feed, Arc::clone(&self.task_registry));
            spawn_sessions_dir_watcher(&feed, sessions_dir);
        }
        Ok((feed, created))
    }

    /// Authenticate `session_token` as `ListSessions` does: the GitHub user it names, mapped to
    /// the OS user whose sessions it may list.
    pub fn os_user_for_token(&self, session_token: &str) -> Result<String, Status> {
        let github_user = (self.user_resolver)(session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        self.config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))
    }

    /// The sessions base of `os_user` on this host.
    pub fn sessions_base_for_os_user(&self, os_user: &str) -> Result<PathBuf, Status> {
        tddy_daemon_kernel::user_paths::sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve sessions path"))
    }

    /// This host's sessions for `os_user`, read and enriched — the own-host half of
    /// `ListSessions`, shared with the `WatchSessions` feed's own lister.
    pub async fn list_own_sessions_for_user(
        &self,
        os_user: &str,
    ) -> Result<Vec<SessionEntry>, Status> {
        let sessions_base = self.sessions_base_for_os_user(os_user)?;
        let live = self.live_sessions().await;
        read_and_enrich_own_sessions(
            self.session_files.context_docs(
                self.git_program()?,
                self.host_git()?,
                Arc::clone(&self.fs),
            )?,
            sessions_base,
            local_instance_id_for_config(&self.config),
            Arc::clone(&self.session_agent_inference),
            Arc::clone(&self.agent_activity_hub),
            Arc::clone(&self.coding_agents),
            Arc::clone(&self.session_records),
            self.host.pull_requests(),
            os_user.to_string(),
            live,
            self.config.spawn_worker_request_timeout(),
        )
        .await
    }
}
