//! The daemon's watch over each project's remote trunk (`#orchestra` 5/9): the host's side of
//! [`tddy_session_activity::trunk_watch::TrunkWatcher`].
//!
//! An orchestrator-role session is subscribed when it starts or resumes
//! ([`DaemonSessionHost::subscribe_orchestrator_to_trunk`]) and falls away when the host stops
//! holding a live agent for it — the watcher's liveness sweep drops it. One task
//! ([`DaemonSessionHost::spawn_trunk_watch`]) drives the watcher on the deadline it returns.
//!
//! A project's trunk is read through the daemon's GitHub inbox, by the host's `gh` as the session's OS user when the project is
//! **Local gh**, and through the REST API with the project's GitHub account token otherwise.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tddy_credentials_api::api::CredentialVaults;
use tddy_daemon_kernel::live_sessions::LiveSessions;
use tddy_github_api::api::conditional::{ConditionalRead, ConditionalTransports};
use tddy_github_api::api::pr_api::owner_repo_from_remote_url;
use tddy_github_api::api::trunk_feed::{GhApi, GhApiOutput, RepoSlug, TrunkFeed, TrunkReadError};
use tddy_github_inbox_api::api::{GithubInboxFeed, GithubInboxReads, InboxError, RepoReaders};
use tddy_session_activity::trunk_watch::{
    SubscriberLiveness, TrunkPoller, TrunkSource, TrunkSubscription, TrunkWatcher,
};

use tddy_rpc::Status;
use tddy_worktree_service_api::api::session_pull_requests::{
    pull_request_summary, PullRequestSite, PullRequestSummary, SessionPullRequests,
};

use super::session_acting_identity::SessionAccountAccess;
use super::DaemonSessionHost;

/// The longest the driver sleeps between steps: how soon a new subscriber's first poll is made,
/// and how soon a stopped one is dropped.
const LONGEST_STEP_WAIT: Duration = Duration::from_secs(5);
/// The shortest, so a poller due now is not spun on.
const SHORTEST_STEP_WAIT: Duration = Duration::from_secs(1);
/// How long a just-started session counts as live before the host's own snapshot must show it.
const START_GRACE: Duration = Duration::from_secs(60);

/// Builds the host's inbox over the readers the host registers.
pub type InboxOverReaders =
    Box<dyn FnOnce(Arc<dyn RepoReaders>) -> Arc<dyn GithubInboxFeed> + Send>;

/// What the trunk and pull-request watches reach GitHub through.
pub struct TrunkGithub {
    pub inbox_over: InboxOverReaders,
    pub transports: Arc<dyn ConditionalTransports>,
}

/// What the host keeps to watch trunks: the watcher, the sessions' liveness, and the inbox the
/// trunk is read through. The same inbox reads the pull requests assigned to work items, watched
/// by the wiring beside the trunk watcher.
pub(crate) struct TrunkWatching {
    watcher: Arc<TrunkWatcher>,
    liveness: Arc<HostLiveness>,
    inbox: Arc<dyn GithubInboxFeed>,
    /// Registers how a repository is read, for the trunk watch and for a session's PR view alike.
    source: Arc<HostTrunkSource>,
    /// The pull requests assigned to work items, watched through the same inbox.
    pub(crate) pr_wiring: Arc<super::svc_pr_watch_wiring::PrWatchWiring>,
    /// The host's credential vaults, late-bound: filled by [`DaemonSessionHost::
    /// with_credential_vaults`] whenever the vaults are attached, whatever the builders' order.
    pub(crate) vaults: Arc<HostVaults>,
}

impl TrunkWatching {
    /// The inbox as the reads every pull-request consumer shares.
    pub(crate) fn inbox_reads(&self) -> Arc<dyn GithubInboxReads> {
        Arc::clone(&self.inbox) as Arc<dyn GithubInboxReads>
    }
}

/// The transport that reads each repository, registered as projects are subscribed. A repository
/// is read with the credential of the project that most recently subscribed to it; the token
/// itself is resolved on every read, so a rotated one is picked up without a re-subscribe.
#[derive(Default)]
struct HostRepoReaders {
    readers: Mutex<HashMap<RepoSlug, Arc<dyn ConditionalRead>>>,
}

impl HostRepoReaders {
    fn register(&self, repo: &RepoSlug, reader: Arc<dyn ConditionalRead>) {
        self.readers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(repo.clone(), reader);
    }
}

impl RepoReaders for HostRepoReaders {
    fn reader_for(&self, repo: &RepoSlug) -> Result<Arc<dyn ConditionalRead>, InboxError> {
        self.readers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(repo)
            .cloned()
            .ok_or_else(|| {
                InboxError::Unavailable(format!(
                    "no project has registered a credential for {}/{}",
                    repo.owner, repo.name
                ))
            })
    }
}

/// Which subscribed sessions are live: the host's snapshot, taken before each step, and the
/// sessions started since, which the snapshot may not hold yet. Shared by every watcher the host
/// drives on a timer — the trunk watch and the codebase-connection watch answer the same question.
pub struct HostLiveness {
    snapshot: RwLock<LiveSessions>,
    just_started: Mutex<HashMap<String, Instant>>,
}

impl Default for HostLiveness {
    fn default() -> Self {
        Self {
            snapshot: RwLock::new(LiveSessions::default()),
            just_started: Mutex::new(HashMap::new()),
        }
    }
}

impl HostLiveness {
    pub fn new() -> Self {
        Self::default()
    }

    /// Replace the snapshot of live sessions the host's own state answers now.
    pub fn refresh(&self, snapshot: LiveSessions) {
        *self.snapshot.write().unwrap_or_else(|e| e.into_inner()) = snapshot;
    }

    /// Count a session that started moments ago as live, before any snapshot holds it.
    pub fn note_started(&self, session_id: &str) {
        self.just_started
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(session_id.to_string(), Instant::now());
    }

    /// Forget the starts whose grace has passed: from then on the snapshot alone decides.
    pub fn forget_expired_starts(&self) {
        self.just_started
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, at| at.elapsed() < START_GRACE);
    }
}

impl SubscriberLiveness for HostLiveness {
    fn is_live(&self, session_id: &str) -> bool {
        let in_snapshot = self
            .snapshot
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .contains(session_id);
        in_snapshot
            || self
                .just_started
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(session_id)
                .is_some_and(|at| at.elapsed() < START_GRACE)
    }
}

/// `gh api -i` as an OS user, for the `gh` conditional transport.
struct HostGh {
    cli: tddy_host_service::GithubCli,
    os_user: String,
    hostname: String,
}

#[async_trait]
impl GhApi for HostGh {
    async fn api_with_headers(
        &self,
        path: &str,
        if_none_match: Option<&str>,
    ) -> Result<GhApiOutput, TrunkReadError> {
        let (cli, os_user, hostname) = (
            self.cli.clone(),
            self.os_user.clone(),
            self.hostname.clone(),
        );
        let (path, etag) = (path.to_string(), if_none_match.map(str::to_string));
        let (stdout, exit_code) = tokio::task::spawn_blocking(move || {
            cli.api_with_headers(&os_user, &hostname, &path, etag.as_deref())
        })
        .await
        .map_err(|e| TrunkReadError(e.to_string()))?
        .map_err(|refusal| TrunkReadError(format!("{refusal:?}")))?;
        Ok(GhApiOutput { stdout, exit_code })
    }
}

/// The host's credential vaults, late-bound: the daemon's assembly installs the trunk watch
/// before it attaches its vaults, so the source cannot keep a copy of the host taken before they
/// existed. The cell is filled by whichever builder attaches the vaults, and every project-account
/// token resolution reads it — so a vault attached after [`DaemonSessionHost::with_trunk_watch`]
/// is seen from the first read.
#[derive(Default)]
pub(crate) struct HostVaults(RwLock<Option<Arc<dyn CredentialVaults>>>);

impl HostVaults {
    pub(crate) fn put(&self, vaults: Arc<dyn CredentialVaults>) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = Some(vaults);
    }

    fn get(&self) -> Option<Arc<dyn CredentialVaults>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Builds a project's poller from its row on this host.
struct HostTrunkSource {
    host: DaemonSessionHost,
    plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
    inbox: Arc<dyn GithubInboxFeed>,
    transports: Arc<dyn ConditionalTransports>,
    readers: Arc<HostRepoReaders>,
    vaults: Arc<HostVaults>,
}

/// The GitHub token `subject`'s vault holds for the project's account, read from the project's
/// row as it is now.
fn project_account_token(
    host: &DaemonSessionHost,
    vaults: &HostVaults,
    subscription: &TrunkSubscription,
    subject: &str,
) -> Result<String, String> {
    let row = host
        .project_row(
            &subscription.os_user,
            &subscription.session_id,
            &subscription.project_id,
        )
        .ok_or_else(|| "the project's row cannot be read".to_string())?;
    SessionAccountAccess::for_subject(&host.fs, vaults.get(), subject)
        .acting_token(&row.accounts)
        .map(|acting| acting.token)
        .map_err(|refusal| refusal.to_string())
}

/// The GitHub repository `row`'s remote names.
fn repo_of_project(row: &tddy_projects::project_storage::ProjectData) -> Result<RepoSlug, String> {
    owner_repo_from_remote_url(&row.git_url)
        .and_then(|slug| {
            slug.split_once('/').map(|(owner, name)| RepoSlug {
                owner: owner.to_string(),
                name: name.to_string(),
            })
        })
        .ok_or_else(|| format!("{} names no github.com repository", row.git_url))
}

impl HostTrunkSource {
    /// Register how `repo` is read for this project, and answer the feed that reads it through the
    /// inbox.
    fn feed_for(
        &self,
        row: &tddy_projects::project_storage::ProjectData,
        subscription: &TrunkSubscription,
        repo: &RepoSlug,
    ) -> Result<Arc<dyn TrunkFeed>, String> {
        let reader: Arc<dyn ConditionalRead> = if row.local_gh {
            let hostname = tddy_accounts_records::local_gh::github_hostname_of(&row.git_url)
                .map_err(|e| e.to_string())?;
            self.transports.over_gh(Arc::new(HostGh {
                cli: self.host.github_cli.clone(),
                os_user: subscription.os_user.clone(),
                hostname,
            }))
        } else {
            let subject = subscription
                .github_subject
                .clone()
                .ok_or_else(|| "the session's GitHub user is unknown".to_string())?;
            // Resolved now, so a project with no usable account is left unwatched at once, and again
            // on every read, so a token rotated in the vault is picked up without a re-subscribe.
            project_account_token(&self.host, &self.vaults, subscription, &subject)?;
            let (host, vaults, subscription) = (
                self.host.clone(),
                Arc::clone(&self.vaults),
                subscription.clone(),
            );
            self.transports.over_rest(Arc::new(move || {
                project_account_token(&host, &vaults, &subscription, &subject)
                    .map_err(TrunkReadError)
            }))
        };
        self.readers.register(repo, reader);
        Ok(Arc::clone(&self.inbox).trunk_feed())
    }
}

impl TrunkSource for HostTrunkSource {
    fn poller_for(
        &self,
        subscription: &TrunkSubscription,
    ) -> Result<(TrunkPoller, String), String> {
        let row = self
            .host
            .project_row(
                &subscription.os_user,
                &subscription.session_id,
                &subscription.project_id,
            )
            .ok_or_else(|| "the project's row cannot be read".to_string())?;
        let repo = repo_of_project(&row)?;
        let projects_dir = tddy_daemon_kernel::user_paths::projects_path_for_user(
            &subscription.os_user,
            Some(self.host.tddy_data_dir()),
        )
        .ok_or_else(|| "could not resolve the projects path".to_string())?;
        let git = tddy_git_exec::resolved_git_program().map_err(|e| e.to_string())?;
        let trunk_ref = tddy_projects::project_storage::effective_integration_base_ref_for_project(
            &git,
            &*self.plumbing,
            &*self.host.fs,
            &projects_dir,
            &subscription.project_id,
        )
        .map_err(|e| e.to_string())?;
        let branch = trunk_ref
            .split_once('/')
            .map_or(trunk_ref.as_str(), |(_, branch)| branch)
            .to_string();
        let feed = self.feed_for(&row, subscription, &repo)?;
        Ok((TrunkPoller::new(feed, repo, branch), trunk_ref))
    }
}

impl DaemonSessionHost {
    /// Watch the trunks of the projects whose orchestrators run here, publishing each new commit
    /// on `bus` (builder pattern). Nothing is polled until an orchestrator subscribes and
    /// [`Self::spawn_trunk_watch`] runs. `liveness` is the host's shared session-liveness, also
    /// driving the codebase-connection watcher — one answer to "which sessions are live".
    pub fn with_trunk_watch(
        mut self,
        bus: Arc<crate::session_notifications::SessionNotificationBus>,
        liveness: Arc<HostLiveness>,
        plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        github: TrunkGithub,
    ) -> Self {
        let readers = Arc::new(HostRepoReaders::default());
        let vaults = Arc::new(HostVaults::default());
        // The builders' order is not fixed: the daemon attaches its vaults after this, and a test
        // may attach them before — start the cell with whatever the host already holds, so either
        // order is read the same way.
        if let Some(attached) = self.installs.credential_vaults.clone() {
            vaults.put(attached);
        }
        let inbox = (github.inbox_over)(Arc::clone(&readers) as Arc<dyn RepoReaders>);
        let source = Arc::new(HostTrunkSource {
            host: self.clone(),
            plumbing,
            inbox: Arc::clone(&inbox),
            transports: github.transports,
            readers,
            vaults: Arc::clone(&vaults),
        });
        let watcher = Arc::new(TrunkWatcher::new(
            Arc::clone(&source) as Arc<dyn TrunkSource>,
            Arc::clone(&liveness) as Arc<dyn SubscriberLiveness>,
            Arc::clone(&bus),
        ));
        let pr_wiring = Arc::new(super::svc_pr_watch_wiring::PrWatchWiring::new(
            Arc::clone(&inbox) as Arc<dyn GithubInboxReads>,
            Arc::clone(&liveness) as Arc<dyn SubscriberLiveness>,
            bus,
        ));
        self.installs.trunk_watching = Some(Arc::new(TrunkWatching {
            watcher,
            liveness,
            inbox,
            source,
            pr_wiring,
            vaults,
        }));
        self
    }

    /// The trunk watcher installed with [`Self::with_trunk_watch`], or `None` on a host with none.
    pub fn trunk_watcher(&self) -> Option<Arc<TrunkWatcher>> {
        self.installs
            .trunk_watching
            .as_ref()
            .map(|watching| Arc::clone(&watching.watcher))
    }

    /// Subscribe a running orchestrator-role session to its project's trunk. A trunk that cannot be
    /// watched (no GitHub remote, no identity) is logged and the session runs on without it.
    pub(crate) fn subscribe_orchestrator_to_trunk(
        &self,
        os_user: &str,
        project_id: &str,
        session_id: &str,
        session_token: &str,
    ) {
        let Some(watching) = &self.installs.trunk_watching else {
            return;
        };
        watching.liveness.note_started(session_id);
        if let Err(reason) = watching.watcher.subscribe(TrunkSubscription {
            project_id: project_id.to_string(),
            os_user: os_user.to_string(),
            session_id: session_id.to_string(),
            github_subject: (self.user_resolver())(session_token),
        }) {
            log::warn!(
                target: "tddy_daemon::trunk_watch",
                "session {session_id} does not watch its project's trunk: {reason}"
            );
        }
    }

    /// The task that drives the trunk watcher on the deadline it returns, or `None` on a host
    /// with no watcher.
    pub fn spawn_trunk_watch(&self) -> Option<tokio::task::JoinHandle<()>> {
        let watching = Arc::clone(self.installs.trunk_watching.as_ref()?);
        let host = self.clone();
        Some(tokio::spawn(async move {
            loop {
                watching.liveness.refresh(host.live_sessions().await);
                watching.liveness.forget_expired_starts();
                let now = tddy_daemon_kernel::now_unix_ms();
                watching.inbox.step(now).await;
                watching.pr_wiring.step(now).await;
                let wait = watching
                    .watcher
                    .step(now)
                    .await
                    .map_or(LONGEST_STEP_WAIT, |due| {
                        Duration::from_millis(due.saturating_sub(tddy_daemon_kernel::now_unix_ms()))
                    })
                    .clamp(SHORTEST_STEP_WAIT, LONGEST_STEP_WAIT);
                tokio::time::sleep(wait).await;
            }
        }))
    }
}

impl SessionPullRequests for DaemonSessionHost {
    fn site_for_session(
        &self,
        os_user: &str,
        session_id: &str,
        project_id: &str,
        session_token: &str,
    ) -> Result<PullRequestSite, Status> {
        let watching = self
            .installs
            .trunk_watching
            .as_ref()
            .ok_or_else(|| Status::failed_precondition("this daemon has no GitHub inbox"))?;
        let row = self
            .project_row(os_user, session_id, project_id)
            .ok_or_else(|| Status::not_found("the session's project cannot be read"))?;
        let repo = repo_of_project(&row).map_err(Status::failed_precondition)?;
        let subscription = TrunkSubscription {
            project_id: project_id.to_string(),
            os_user: os_user.to_string(),
            session_id: session_id.to_string(),
            github_subject: (self.user_resolver())(session_token),
        };
        watching
            .source
            .feed_for(&row, &subscription, &repo)
            .map_err(Status::failed_precondition)?;
        Ok(PullRequestSite {
            inbox: watching.inbox.clone(),
            repo,
        })
    }

    fn cached_summary(
        &self,
        os_user: &str,
        project_id: &str,
        branch: &str,
    ) -> Option<PullRequestSummary> {
        let watching = self.installs.trunk_watching.as_ref()?;
        let (_, row) = super::service_util::find_registered_project(
            &*self.project_store(),
            &tddy_daemon_kernel::user_paths::OsUserDirs,
            &self.tddy_data_dir,
            os_user,
            project_id,
        )
        .ok()?;
        let repo = repo_of_project(&row).ok()?;
        pull_request_summary(&*watching.inbox, &repo, branch)
    }
}
