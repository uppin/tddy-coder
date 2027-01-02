//! Two daemons in one process, reaching each other through an in-memory [`PeerForwarder`] — the
//! world the cross-host project-home suites run in (`#start-parity`).
//!
//! `host-a` and `host-b` each hold the same two projects, in their own sessions directory, and see
//! every host on the roster; `host-c` is on the roster with no daemon behind it, so it never
//! answers. A forwarded call — unary, or a start's event stream — is decoded and handed to the
//! addressed daemon's own service, stamped as arriving over LiveKit — the transport a real peer's
//! call arrives on.

#![allow(dead_code)] // each suite uses the part of the world it needs

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use futures_util::StreamExt;
use prost::Message;
#[cfg(feature = "session-stores")]
use tddy_automations_api::api::host_automations::HostAutomations;
use tddy_daemon_extensions::PeerForwarder;
use tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom;
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_daemon_rpc::RpcHandlers;
use tddy_host_service_api::api::caller_hosts::CallerHosts;
use tddy_host_service_api::api::multi_host::{
    DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource,
};
use tddy_projects::project_storage::{write_projects_on, ProjectData};
use tddy_rpc::{Request, RequestMetadata, RequestTransport, Status};
use tddy_service_interface::proto::activity::{
    ActivityService as _, IsSessionTerminalServedRequest,
};
use tddy_service_interface::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_service_interface::proto::session::{
    ListSessionsRequest, SessionService as SessionServiceTrait, StartSessionRequest,
};
use tddy_service_interface::proto::tasks::{CancelTaskRequest, CancelTaskResponse};
use tddy_service_interface::proto::work_queue::{
    AddWorkItemRequest, GetWorkQueueRequest, ListProjectWorkQueuesRequest, WorkQueueService,
};
#[cfg(feature = "session-stores")]
use tddy_session_activity::project_notification_log::ProjectNotificationLog;
#[cfg(feature = "session-stores")]
use tddy_session_activity::session_notifications::{
    RecordingSessionNotificationSubscriber, SessionNotificationBus,
};
#[cfg(feature = "session-stores")]
use tddy_session_activity::session_watches::logged::LoggedSessionWatches;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::peer_routing::PeerRouting;
use tddy_session_lifecycle::test_util::{test_config, TEST_TOKEN, TEST_USER};
use tddy_session_lifecycle::CliSessionManager;
use tddy_task_api::api::TaskId;
use tddy_tool_engine::exec_tool_entry::EXEC_TOOL_SERVICE;
use tokio::sync::mpsc;

pub const THIS_PROJECT: &str = "019d105b-ac0f-78d3-9a89-409731145a3b";
pub const OTHER_PROJECT: &str = "019d105b-ac0f-78d3-9a89-409731145a3c";
pub const HOST_A: &str = "host-a";
pub const HOST_B: &str = "host-b";
pub const SILENT_HOST: &str = "host-c";
/// A second user every support daemon's token resolver knows, for a suite that tells one user's
/// work from another's (`#start-tab` 6/8). Only a daemon built by [`a_host_serving_another_user`]
/// maps it to an OS user.
pub const ANOTHER_USERS_TOKEN: &str = "another-users-token";
pub const ANOTHER_USER: &str = "someone-else";
pub const SESSION_SERVICE: &str = "session.SessionService";
pub const TASKS_SERVICE: &str = "tasks.TaskService";
pub const ACTIVITY_SERVICE: &str = tddy_service_interface::session_activity::ACTIVITY_SERVICE;
pub const WORK_QUEUE_SERVICE: &str = "work_queue.WorkQueueService";

// ── the hosts ────────────────────────────────────────────────────────────────────────────────

/// Every eligible host, as each daemon's roster lists them: the two daemons and one that never
/// answers.
pub struct TheCommonRoom;

#[async_trait::async_trait]
impl EligibleDaemonSource for TheCommonRoom {
    fn list_eligible_daemons(&self) -> Vec<EligibleDaemonInfo> {
        [HOST_A, HOST_B, SILENT_HOST]
            .into_iter()
            .map(|id| EligibleDaemonInfo {
                instance_id: DaemonInstanceId(id.to_string()),
                label: id.to_string(),
            })
            .collect()
    }
}

/// The transport between the in-process daemons: a forwarded call is decoded and handed to the
/// addressed daemon's own service, exactly as its LiveKit RPC participant would. A host with no
/// daemon registered here is unreachable.
#[derive(Default)]
pub struct InProcessPeers {
    daemons: RwLock<HashMap<String, Arc<TestDaemon>>>,
    /// Hosts that take every call and never answer: a peer whose link has gone quiet.
    never_answering: RwLock<HashSet<String>>,
    /// Every unary call made, as `(peer, service, method)`, in the order it was made — answered or not.
    unary_calls: Mutex<Vec<(String, String, String)>>,
    /// Hosts whose link is down: every call to one fails at once as unavailable, until restored.
    cut: RwLock<HashSet<String>>,
    /// The public keys the daemons announced: the fleet's key directory, which the common-room
    /// advertisement fills for real.
    announced_keys: RwLock<
        HashMap<tddy_github_session_token::KeyId, tddy_github_session_token::Ed25519VerifyingKey>,
    >,
}

#[async_trait::async_trait]
impl tddy_daemon_auth_session_tokens::KeyDirectory for InProcessPeers {
    async fn public_key_for(
        &self,
        key_id: &tddy_github_session_token::KeyId,
    ) -> anyhow::Result<Option<tddy_github_session_token::Ed25519VerifyingKey>> {
        Ok(self.announced_keys.read().unwrap().get(key_id).copied())
    }
}

impl InProcessPeers {
    /// `instance_id` takes every call from now on and never answers it.
    pub fn never_answers(&self, instance_id: &str) {
        self.never_answering
            .write()
            .unwrap()
            .insert(instance_id.to_string());
    }

    /// A daemon's signing identity, a new one per call, announced to the fleet: the tokens it signs
    /// with, verifying every announced daemon's.
    pub fn a_signing_identity(self: &Arc<Self>) -> tddy_daemon_auth_session_tokens::SessionTokens {
        let signer = {
            let mut announced = self.announced_keys.write().unwrap();
            let seed = u8::try_from(announced.len() + 1).expect("a fleet of fewer than 256");
            let signer = tddy_github_session_token::SessionTokenSigner::new(
                tddy_github_session_token::Ed25519SigningKey::from_bytes(&[seed; 32]),
            );
            announced.insert(signer.key_id().clone(), signer.verifying_key());
            signer
        };
        tddy_daemon_auth_session_tokens::SessionTokens::new(
            signer,
            Arc::clone(self) as Arc<dyn tddy_daemon_auth_session_tokens::KeyDirectory>,
        )
    }

    /// `instance_id`'s link goes down: every call to it fails as unavailable until
    /// [`Self::restore_link`].
    pub fn cut_link(&self, instance_id: &str) {
        self.cut.write().unwrap().insert(instance_id.to_string());
    }

    /// `instance_id`'s link is back: calls reach it again.
    pub fn restore_link(&self, instance_id: &str) {
        self.cut.write().unwrap().remove(instance_id);
    }

    /// How many times `method` of `service` was asked of `peer`.
    pub fn times_asked(&self, peer: &str, service: &str, method: &str) -> usize {
        self.unary_calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(p, s, m)| p == peer && s == service && m == method)
            .count()
    }

    pub fn register(&self, instance_id: &str, daemon: Arc<TestDaemon>) {
        self.daemons
            .write()
            .unwrap()
            .insert(instance_id.to_string(), daemon);
    }

    pub fn daemon(&self, peer_id: &str) -> Result<Arc<TestDaemon>, Status> {
        self.daemons
            .read()
            .unwrap()
            .get(peer_id)
            .cloned()
            .ok_or_else(|| Status::unavailable(format!("daemon {peer_id} does not answer")))
    }
}

pub fn arriving_from_a_peer<T>(inner: T) -> Request<T> {
    Request::with_metadata(inner, RequestMetadata::over(RequestTransport::LiveKit))
}

#[async_trait::async_trait]
impl PeerForwarder for InProcessPeers {
    async fn is_connected(&self) -> bool {
        true
    }

    async fn call_unary(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, Status> {
        self.unary_calls.lock().unwrap().push((
            peer_id.to_string(),
            service.to_string(),
            method.to_string(),
        ));
        if self.never_answering.read().unwrap().contains(peer_id) {
            std::future::pending::<()>().await;
        }
        if self.cut.read().unwrap().contains(peer_id) {
            return Err(Status::unavailable(format!(
                "the link to {peer_id} is down"
            )));
        }
        let daemon = self.daemon(peer_id)?;
        match (service, method) {
            // A peer asked whether it serves a session's main terminal (`#home-inbox` 10/11).
            (ACTIVITY_SERVICE, "IsSessionTerminalServed") => {
                let req = IsSessionTerminalServedRequest::decode(body.as_slice()).unwrap();
                daemon
                    .connection()
                    .activity_service()
                    .is_session_terminal_served(arriving_from_a_peer(req))
                    .await
                    .map(|r| r.into_inner().encode_to_vec())
            }
            (EXEC_TOOL_SERVICE, "ExecuteTool") => {
                let req = ExecuteToolRequest::decode(body.as_slice()).unwrap();
                daemon
                    .execute_tool(arriving_from_a_peer(req))
                    .await
                    .map(|r| r.into_inner().encode_to_vec())
            }
            (SESSION_SERVICE, "ListSessions") => {
                let req = ListSessionsRequest::decode(body.as_slice()).unwrap();
                daemon
                    .list_sessions(arriving_from_a_peer(req))
                    .await
                    .map(|r| r.into_inner().encode_to_vec())
            }
            // A start's cancel, forwarded by the host the orchestrator is on: the peer's own task
            // registry, which its launch sessions run the start's task in.
            (TASKS_SERVICE, "CancelTask") => {
                let req = CancelTaskRequest::decode(body.as_slice()).unwrap();
                cancel_task_in(&daemon, req)
                    .await
                    .map(|r| r.encode_to_vec())
            }
            // A project's stacks, and one stack by its address (`#orchestrators` 9/11).
            (WORK_QUEUE_SERVICE, "ListProjectWorkQueues") => {
                let req = ListProjectWorkQueuesRequest::decode(body.as_slice()).unwrap();
                daemon
                    .list_project_work_queues(arriving_from_a_peer(req))
                    .await
                    .map(|r| r.into_inner().encode_to_vec())
            }
            (WORK_QUEUE_SERVICE, "GetWorkQueue") => {
                let req = GetWorkQueueRequest::decode(body.as_slice()).unwrap();
                daemon
                    .get_work_queue(arriving_from_a_peer(req))
                    .await
                    .map(|r| r.into_inner().encode_to_vec())
            }
            (WORK_QUEUE_SERVICE, "AddWorkItem") => {
                let req = AddWorkItemRequest::decode(body.as_slice()).unwrap();
                daemon
                    .add_work_item(arriving_from_a_peer(req))
                    .await
                    .map(|r| r.into_inner().encode_to_vec())
            }
            other => Err(Status::unimplemented(format!(
                "the in-process peers do not serve {other:?}"
            ))),
        }
    }

    async fn call_server_stream(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<mpsc::Receiver<Result<Vec<u8>, Status>>, Status> {
        let daemon = self.daemon(peer_id)?;
        match (service, method) {
            // A start addressed at another host: the peer runs it and streams its events back.
            (SESSION_SERVICE, "StreamStartSession") => {
                let req = StartSessionRequest::decode(body.as_slice()).unwrap();
                let mut events = daemon
                    .stream_start_session(arriving_from_a_peer(req))
                    .await?
                    .into_inner();
                let (tx, rx) = mpsc::channel(16);
                tokio::spawn(async move {
                    while let Some(event) = events.next().await {
                        let frame = event.map(|e| e.encode_to_vec());
                        if tx.send(frame).await.is_err() {
                            return;
                        }
                    }
                });
                Ok(rx)
            }
            other => Err(Status::unimplemented(format!(
                "the in-process peers serve no stream {other:?}"
            ))),
        }
    }
}

/// `CancelTask` as the peer's `TaskService` answers it for a task it runs: the registry the daemon's
/// launch sessions own, signalled; `NOT_FOUND` when no such task is registered there.
async fn cancel_task_in(
    daemon: &TestDaemon,
    req: CancelTaskRequest,
) -> Result<CancelTaskResponse, Status> {
    let registry = daemon.connection().task_registry();
    if registry.cancel_task(&TaskId(req.task_id)).await {
        Ok(CancelTaskResponse {
            ok: true,
            message: String::new(),
        })
    } else {
        Err(Status::not_found("task not found"))
    }
}

pub fn a_daemon_named(
    instance_id: &str,
    sessions_base: &Path,
    peers: Arc<InProcessPeers>,
) -> TestDaemon {
    daemon_over(
        test_config(tddy_fs_testing::disk_fs()),
        instance_id,
        sessions_base,
        peers,
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
    )
}

/// [`a_daemon_named`], except that the test user maps to the OS user this process runs as. A probe
/// that runs as an agent's OS user needs that user to resolve on this machine, which the fixture's
/// `testdev` does not here.
pub fn a_daemon_as_current_user(
    instance_id: &str,
    sessions_base: &Path,
    peers: Arc<InProcessPeers>,
) -> TestDaemon {
    daemon_over(
        config_mapping_test_user_to(&current_os_user()),
        instance_id,
        sessions_base,
        peers,
        Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
    )
}

/// The OS user this test process runs as, which resolves in the passwd database.
pub fn current_os_user() -> String {
    tddy_testing_commons::os_user::this_os_user().name
}

/// The test config, with [`TEST_USER`] mapped to `os_user` rather than the fixture's `testdev`.
/// [`a_host`], whose config also maps [`ANOTHER_USER`] to an OS user of its own, so
/// [`ANOTHER_USERS_TOKEN`] can start work there (`#start-tab` 6/8).
pub fn a_host_serving_another_user(instance_id: &str, peers: &Arc<InProcessPeers>) -> Host {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, "").unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        format!(
            "- github_user: \"{TEST_USER}\"\n  os_user: \"testdev\"\n\
             - github_user: \"{ANOTHER_USER}\"\n  os_user: \"{ANOTHER_USER}\"\n"
        ),
    )
    .unwrap();
    let config = tddy_daemon_kernel_config::DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path)
        .expect("config must parse");
    host_built_by(instance_id, peers, config)
}

fn config_mapping_test_user_to(os_user: &str) -> tddy_daemon_kernel_config::DaemonConfig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("daemon.yaml");
    std::fs::write(&path, "").unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        format!("- github_user: \"{TEST_USER}\"\n  os_user: \"{os_user}\"\n"),
    )
    .unwrap();
    tddy_daemon_kernel_config::DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path)
        .expect("config must parse")
}

fn daemon_over(
    config: tddy_daemon_kernel_config::DaemonConfig,
    instance_id: &str,
    sessions_base: &Path,
    peers: Arc<InProcessPeers>,
    terminals: Arc<CliSessionManager>,
) -> TestDaemon {
    daemon_over_customised(
        config,
        instance_id,
        sessions_base,
        peers,
        Arc::new(TheCommonRoom),
        terminals,
        |host| host,
    )
}

/// [`daemon_over`], with `customise` given the host before its handlers are installed on it: the
/// `with_*` a suite wants on it, which cannot be added afterwards.
fn daemon_over_customised(
    config: tddy_daemon_kernel_config::DaemonConfig,
    instance_id: &str,
    sessions_base: &Path,
    peers: Arc<InProcessPeers>,
    roster: Arc<dyn EligibleDaemonSource>,
    terminals: Arc<CliSessionManager>,
    customise: impl FnOnce(DaemonSessionHost) -> DaemonSessionHost,
) -> TestDaemon {
    daemon_over_with_host_service(
        DaemonShape {
            config,
            instance_id: instance_id.to_string(),
            registered_as: instance_id.to_string(),
            roster,
        },
        sessions_base,
        peers,
        terminals,
        customise,
        None,
    )
}

/// What a support daemon is built as, as one argument: its configuration, the durable id it is
/// filed under, the id it answers the common room under (`registered_as`, which differs from
/// `instance_id` on a daemon that mints its routing id per run), and the roster it routes against.
pub struct DaemonShape {
    pub config: tddy_daemon_kernel_config::DaemonConfig,
    pub instance_id: String,
    pub registered_as: String,
    pub roster: Arc<dyn EligibleDaemonSource>,
}

impl DaemonShape {
    /// The config with the daemon's own id pinned into it, as every builder does before it builds.
    fn configured(&self) -> tddy_daemon_kernel_config::DaemonConfig {
        let mut config = self.config.clone();
        config.daemon_instance_id = Some(self.instance_id.clone());
        config
    }
}

/// [`DaemonShape`] from its parts, the way most builders name them.
fn a_daemon_shape(
    config: tddy_daemon_kernel_config::DaemonConfig,
    instance_id: &str,
    registered_as: &str,
    roster: Arc<dyn EligibleDaemonSource>,
) -> DaemonShape {
    DaemonShape {
        config,
        instance_id: instance_id.to_string(),
        registered_as: registered_as.to_string(),
        roster,
    }
}

/// [`daemon_over_customised`], with the project-home tools answering host questions from
/// `host_service` instead of the hosts that reach none [`TestDaemon::from_host`] attaches.
fn daemon_over_with_host_service(
    shape: DaemonShape,
    sessions_base: &Path,
    peers: Arc<InProcessPeers>,
    terminals: Arc<CliSessionManager>,
    customise: impl FnOnce(DaemonSessionHost) -> DaemonSessionHost,
    host_service: Option<Arc<dyn CallerHosts>>,
) -> TestDaemon {
    let config = shape.configured();
    let base = sessions_base.to_path_buf();
    let routing = PeerRouting::new(
        config.clone(),
        shape.roster,
        Some(CommonRoom::new(peers, &config)),
    );
    let host = DaemonSessionHost::new(
        tddy_fs_testing::disk_fs(),
        config.clone(),
        Arc::new(move |_| Some(base.clone())),
        sessions_base.to_path_buf(),
        Arc::new(|token| match token {
            TEST_TOKEN => Some(TEST_USER.to_string()),
            ANOTHER_USERS_TOKEN => Some(ANOTHER_USER.to_string()),
            _ => None,
        }),
        None,
        tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
        routing,
        Arc::new(tddy_daemon_kernel_api::api::operator_channel::NoOperatorChannel),
        terminals,
        tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_session_lifecycle_testing::a_host_assembly(),
    )
    .with_session_tools(tddy_tool_engine::session_tools())
    .with_launch_scripts(Arc::new(
        tddy_session_lifecycle::test_util::NoCachedLaunchScripts,
    ))
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ));
    let host = with_worktree_operations(with_session_files(host), sessions_base);
    let daemon = match host_service {
        Some(host_service) => {
            let (host, handlers) = RpcHandlers::install(customise(host));
            handlers.attach_host_service(host_service);
            TestDaemon::from_handlers(
                tddy_session_lifecycle::test_util::TestDaemon::from_arc(Arc::new(host)),
                handlers,
            )
        }
        None => TestDaemon::from_host(customise(host)),
    };
    daemon.as_arc().install_sandbox_rpc_bridge();
    daemon
}

/// The real session files, for the wiring part whose suites read and write them; it knows no
/// recipe, so a session listing carries attachments alone.
#[cfg(feature = "real-worktrees")]
fn with_session_files(host: DaemonSessionHost) -> DaemonSessionHost {
    host.with_session_files(Arc::new(
        tddy_session_files::host_session_files::SessionFilesOnHost {
            manifests: Arc::new(tddy_session_lifecycle::test_util::NoKnownRecipes),
        },
    ))
}

/// Session files that list no context document: the real ones are an implementation this crate's
/// own suites may not name.
#[cfg(not(feature = "real-worktrees"))]
fn with_session_files(host: DaemonSessionHost) -> DaemonSessionHost {
    host.with_session_files(Arc::new(
        tddy_session_lifecycle::test_util::NoContextDocuments,
    ))
}

/// The worktree operations, git, git-operation runner and size calculator the daemon's runtime
/// installs. A tests-only wiring part turns `real-worktrees` on; this crate's own suites may not
/// name the implementations, so their hosts have the testing crate's git and no worktree
/// operations, and refuse, by name, the work that needs those.
#[cfg(feature = "real-worktrees")]
fn with_worktree_operations(host: DaemonSessionHost, sessions_base: &Path) -> DaemonSessionHost {
    host.with_host_git(Arc::new(tddy_git::GitCli))
        .with_host_worktrees(Arc::new(
            tddy_worktree_service::host_worktrees::GitHostWorktrees,
        ))
        .with_session_git_op_runner(Arc::new(
            tddy_worktree_service::host_worktrees::GitHostWorktrees,
        ))
        .with_worktree_size_calculator(Arc::new(
            tddy_worktree_service::worktrees::WorktreeSizeCalculator::new(
                tddy_worktree_service_rules::sizes::projects_stats_cache_root(sessions_base),
                tddy_worktree_service::worktrees::DAEMON_SIZE_WALK_PERMITS,
                tddy_fs_testing::disk_fs(),
            ),
        ))
}

#[cfg(not(feature = "real-worktrees"))]
fn with_worktree_operations(host: DaemonSessionHost, _sessions_base: &Path) -> DaemonSessionHost {
    host.with_host_git(tddy_git_testing::repo_git())
}

/// The host service over `operator_home` a daemon built by [`daemon_over_customised`]
/// answers host questions from: the daemon's own config and resolver, the fixture's files.
#[cfg(feature = "real-worktrees")]
fn a_host_service_over(
    config: &tddy_daemon_kernel_config::DaemonConfig,
    sessions_base: &Path,
    operator_home: PathBuf,
) -> Arc<tddy_host_service::HostServiceImpl> {
    Arc::new(
        tddy_host_service::HostServiceImpl::new(
            config.clone(),
            sessions_base,
            Arc::new(|token: &str| (token == TEST_TOKEN).then(|| TEST_USER.to_string())),
            tddy_fs_testing::disk_fs(),
        )
        .with_host_user_files(Arc::new(AnOperatorHome {
            home: operator_home,
        })),
    )
}

// ── the projects and sessions ────────────────────────────────────────────────────────────────

pub fn git(cwd: &Path, args: &[&str]) {
    let status = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(cwd)
        .env("GIT_AUTHOR_NAME", "Test")
        .env("GIT_AUTHOR_EMAIL", "t@t.com")
        .env("GIT_COMMITTER_NAME", "Test")
        .env("GIT_COMMITTER_EMAIL", "t@t.com")
        .status()
        .unwrap_or_else(|e| panic!("git {args:?} failed to run: {e}"));
    assert!(status.success(), "git {args:?} must succeed in {cwd:?}");
}

pub fn git_stdout(cwd: &Path, args: &[&str]) -> String {
    let out = tddy_workspace_bins::git_stub::command()
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap_or_else(|e| panic!("git {args:?} failed to run: {e}"));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn a_repo_with_origin() -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q", "-b", "main"]);
    // The daemon's own git commands (a session worktree's commit) do not carry the test's env
    // identity; a CI runner has no global one.
    git(repo.path(), &["config", "user.name", "Test"]);
    git(repo.path(), &["config", "user.email", "t@t.com"]);
    git(
        repo.path(),
        &["commit", "-q", "--allow-empty", "-m", "init"],
    );
    git(
        repo.path(),
        &["remote", "add", "origin", repo.path().to_str().unwrap()],
    );
    git(repo.path(), &["push", "-q", "-u", "origin", "main"]);
    repo
}

pub fn a_project(project_id: &str, repo: &Path) -> ProjectData {
    ProjectData {
        project_id: project_id.to_string(),
        name: project_id.to_string(),
        git_url: String::new(),
        main_repo_path: repo.display().to_string(),
        main_branch_ref: Some("origin/main".to_string()),
        remote_name: None,
        host_repo_paths: Default::default(),
        accounts: Vec::new(),
        local_gh: false,
        home_session_id: None,
        orchestrator_defaults: None,
        lifecycle: Default::default(),
    }
}

/// The session a start the home session began answers to. `started` is the `StartSession` answer's
/// JSON, which carries the start's handle; the start is polled with `GetSessionStart` until it is no
/// longer running, and it must have succeeded (`#start-parity` 4/9).
pub async fn session_started_by(daemon: &TestDaemon, home: &str, started: &str) -> String {
    let handle: serde_json::Value =
        serde_json::from_str(started).expect("the start's handle is JSON");
    let start_id = handle["start_id"].as_str().expect("a start_id").to_string();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    loop {
        let answer = daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: home.to_string(),
                tool_name: "GetSessionStart".to_string(),
                args_json: serde_json::json!({ "start_id": start_id }).to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .expect("GetSessionStart is served to the home session")
            .into_inner();
        assert!(!answer.is_error, "{}", answer.error_message);
        let record: serde_json::Value =
            serde_json::from_str(&answer.result_json).expect("the record is JSON");
        match record["state"].as_str() {
            Some("running") => {}
            Some("succeeded") => {
                return record["session_id"]
                    .as_str()
                    .expect("a succeeded start names its session")
                    .to_string()
            }
            _ => panic!("start {start_id} did not succeed: {record}"),
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "start {start_id} is still running: {record}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

pub async fn a_workspace_in(daemon: &TestDaemon, project_id: &str) -> String {
    daemon
        .start_session(Request::direct(StartSessionRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: project_id.to_string(),
            session_type: "workspace".to_string(),
            ..Default::default()
        }))
        .await
        .expect("workspace session starts")
        .into_inner()
        .session_id
}

/// One daemon's half of the world: its sessions directory and the repos its projects point at.
pub struct Host {
    pub daemon: Arc<TestDaemon>,
    /// The manager the daemon's terminals live in: a test starts a session's child here.
    pub terminals: Arc<CliSessionManager>,
    pub sessions: tempfile::TempDir,
    _repos: (tempfile::TempDir, tempfile::TempDir),
}

impl Host {
    pub fn worktree_of(&self, session_id: &str) -> PathBuf {
        let dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            self.sessions.path(),
            session_id,
        );
        PathBuf::from(
            tddy_changeset_api::api::session_metadata::read_session_metadata_on(
                &tddy_fs_testing::DiskFs,
                &dir,
            )
            .expect("session metadata")
            .repo_path
            .expect("worktree"),
        )
    }

    pub fn make_project_home(&self, session_id: &str) {
        let dir = tddy_changeset_format::session_lifecycle::unified_session_dir_path(
            self.sessions.path(),
            session_id,
        );
        let mut meta = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &dir,
        )
        .unwrap();
        meta.session_role = Some("project-home".to_string());
        tddy_changeset_api::api::session_metadata::write_session_metadata_on(
            &tddy_fs_testing::DiskFs,
            &dir,
            &meta,
        )
        .unwrap();
    }
}

pub fn a_host(instance_id: &str, peers: &Arc<InProcessPeers>) -> Host {
    host_built_by(instance_id, peers, test_config(tddy_fs_testing::disk_fs()))
}

/// [`a_host`] over `config` — for a suite that sets what it tests, such as a short
/// `session_stop.grace_secs` (`#hard-stop` 1/5).
pub fn a_host_configured(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    config: tddy_daemon_kernel_config::DaemonConfig,
) -> Host {
    host_built_by(instance_id, peers, config)
}

/// [`a_host`], whose daemon mints its routing id per run
/// (`daemon_instance_id_append_startup_timestamp`, the shipped desktop template): `instance_id` is
/// the **durable** id the daemon keeps across restarts, and it answers the common room under
/// `<instance_id>-<startup ms>`, registered in `peers` under that routing id. The routing id is
/// returned, since only the daemon's own process knows it otherwise.
pub fn a_host_minting_a_routing_id_per_run(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
) -> (Host, String) {
    let config = a_config_minting_a_routing_id_per_run(instance_id);
    let routing_id =
        tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config(&config);
    let host = host_built_on_roster_named(
        a_daemon_shape(config, instance_id, &routing_id, Arc::new(TheCommonRoom)),
        peers,
        |host, _sessions| host,
    )
    .0;
    (host, routing_id)
}

/// The config of [`a_host_minting_a_routing_id_per_run`]: `instance_id` as the durable id, the
/// startup timestamp appended to the routing id.
pub fn a_config_minting_a_routing_id_per_run(
    instance_id: &str,
) -> tddy_daemon_kernel_config::DaemonConfig {
    let mut config = test_config(tddy_fs_testing::disk_fs());
    config.daemon_instance_id = Some(instance_id.to_string());
    config.daemon_instance_id_append_startup_timestamp = true;
    config
}

/// [`a_host`], whose daemon maps the test user to the OS user this process runs as.
pub fn a_host_as_current_user(instance_id: &str, peers: &Arc<InProcessPeers>) -> Host {
    host_built_by(
        instance_id,
        peers,
        config_mapping_test_user_to(&current_os_user()),
    )
}

/// The operator's files, read from a home on a temp path — whichever OS user is asked for.
#[cfg(feature = "real-worktrees")]
struct AnOperatorHome {
    home: PathBuf,
}

#[cfg(feature = "real-worktrees")]
impl tddy_host_service::host_private_key::HostUserFiles for AnOperatorHome {
    fn home_dir(&self, _os_user: &str) -> Result<PathBuf, String> {
        Ok(self.home.clone())
    }

    fn read_as_user(&self, _os_user: &str, path: &Path) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|e| e.to_string())
    }

    fn list_files_as_user(&self, _os_user: &str, dir: &Path) -> Result<Vec<PathBuf>, String> {
        Err(format!("{} is not listed by this stand-in", dir.display()))
    }
}

/// [`a_host`], whose project-home tools answer host questions from a host service reading an
/// operator home with no SSH config and no Coder account — a host that reaches no derived
/// host, on any machine (`#remote-shell` 11/11). The home is returned with the host: it must
/// outlive it.
#[cfg(feature = "real-worktrees")]
pub fn a_host_with_operator_home(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
) -> (Host, tempfile::TempDir) {
    let operator_home = tempfile::tempdir().unwrap();
    let host = host_built_with_host_service(
        instance_id,
        peers,
        test_config(tddy_fs_testing::disk_fs()),
        operator_home.path().to_path_buf(),
        |host, _sessions| host,
    );
    (host, operator_home)
}

/// [`a_host_with_operator_home`], whose daemon maps the test user to the OS user this process runs
/// as -- a start on a target runs as that user, which must resolve on this machine -- and finds the
/// `claude` coding agent at `claude`, a stub the suite writes. A start on a target resolves its
/// agent on this host before it runs the target's own by its bare command, so a host with no
/// `claude` installed refuses the start before any remote call.
#[cfg(feature = "real-worktrees")]
pub fn a_host_as_current_user_with_operator_home_running_claude_as(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    claude: &Path,
) -> (Host, tempfile::TempDir) {
    let operator_home = tempfile::tempdir().unwrap();
    let agents = tddy_session_lifecycle::test_util::coding_agents_with_binaries(
        &tddy_fs_testing::disk_fs(),
        tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
        &[("claude", claude)],
    );
    let host = host_built_with_host_service(
        instance_id,
        peers,
        config_mapping_test_user_to(&current_os_user()),
        operator_home.path().to_path_buf(),
        move |host, _sessions| host.with_coding_agents(agents),
    );
    (host, operator_home)
}

fn host_built_by(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    config: tddy_daemon_kernel_config::DaemonConfig,
) -> Host {
    host_built_with(instance_id, peers, config, |host, _sessions| host)
}

/// [`a_host`] with a custom [`WorktreeCut`](tddy_session_lifecycle::connection_service::worktree_cut::WorktreeCut) port.
pub fn a_host_with_worktree_cut(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    worktree_cut: Arc<dyn tddy_session_lifecycle::connection_service::worktree_cut::WorktreeCut>,
) -> Host {
    host_built_with(
        instance_id,
        peers,
        test_config(tddy_fs_testing::disk_fs()),
        move |host, _sessions| host.with_worktree_cut(worktree_cut),
    )
}

/// [`a_host_as_current_user_with_gh_at`] with a custom
/// [`SessionGitOpRunner`](tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner).
#[cfg(feature = "real-worktrees")]
pub fn a_host_as_current_user_with_gh_and_git_op_runner_at(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    gh: &Path,
    runner: Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>,
) -> Host {
    let gh = gh.to_path_buf();
    host_built_with(
        instance_id,
        peers,
        config_mapping_test_user_to(&current_os_user()),
        move |host, _sessions| {
            host.with_github_cli(the_gh_at(gh))
                .with_session_git_op_runner(runner)
        },
    )
}

/// The `gh` at `program`, run as this daemon forks it.
#[cfg(feature = "real-worktrees")]
fn the_gh_at(program: PathBuf) -> tddy_host_service::GithubCli {
    tddy_host_service::GithubCli::at(
        program,
        Arc::new(tddy_spawn::brokered_user_runner::BackendUserRunner::new(
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_fs_testing::disk_fs(),
        )),
    )
}

/// [`a_host_as_current_user`], whose `gh` is the executable at `gh` — a stub the suite writes — so a
/// Local gh project's token is the one that stub answers (`#orchestrators` 7/11).
#[cfg(feature = "real-worktrees")]
pub fn a_host_as_current_user_with_gh_at(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    gh: &Path,
) -> Host {
    let gh = gh.to_path_buf();
    host_built_with(
        instance_id,
        peers,
        config_mapping_test_user_to(&current_os_user()),
        move |host, _sessions| host.with_github_cli(the_gh_at(gh)),
    )
}

/// [`a_host_as_current_user_with_gh_at`] whose daemon-run git settles its SSH key through `gate`
/// (`#key-unlock` 5/7).
#[cfg(feature = "real-worktrees")]
pub fn a_host_as_current_user_with_gh_and_key_gate_at(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    gh: &Path,
    gate: Arc<dyn tddy_worktree_service_api::api::git_key_gate::GitKeyGate>,
) -> Host {
    let gh = gh.to_path_buf();
    host_built_with(
        instance_id,
        peers,
        config_mapping_test_user_to(&current_os_user()),
        move |host, _sessions| host.with_github_cli(the_gh_at(gh)).with_git_key_gate(gate),
    )
}

/// [`a_host_as_current_user_with_gh_at`] whose daemon reads GitHub accounts from `vaults` and
/// settles a locked one through `settle` before an interactive read (`#vault-prompt` 5/5).
#[cfg(feature = "real-worktrees")]
pub fn a_host_as_current_user_with_gh_and_vault_settle_at(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    gh: &Path,
    vaults: Arc<dyn tddy_credentials_api::api::CredentialVaults>,
    settle: tddy_agent_launch::session_vault_settle::SessionVaultSettle,
) -> Host {
    let gh = gh.to_path_buf();
    host_built_with(
        instance_id,
        peers,
        config_mapping_test_user_to(&current_os_user()),
        move |host, _sessions| {
            host.with_github_cli(the_gh_at(gh))
                .with_credential_vaults(vaults)
                .with_session_vault_settle(settle)
        },
    )
}

/// [`a_host_as_current_user_with_gh_at`] that also starts the `claude` coding agent as the
/// executable at `claude`, as [`a_host_running_claude_as`] does (`#orchestrators` 10/11).
#[cfg(feature = "real-worktrees")]
pub fn a_host_running_claude_as_with_gh_at(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    claude: &Path,
    gh: &Path,
) -> Host {
    let agents = tddy_session_lifecycle::test_util::coding_agents_with_binaries(
        &tddy_fs_testing::disk_fs(),
        tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
        &[("claude", claude)],
    );
    let gh = gh.to_path_buf();
    host_built_with(
        instance_id,
        peers,
        config_mapping_test_user_to(&current_os_user()),
        move |host, _sessions| {
            host.with_coding_agents(agents)
                .with_github_cli(the_gh_at(gh))
        },
    )
}

/// [`a_host_as_current_user`], whose daemon starts the `claude` coding agent as the executable at
/// `claude` — a stub the suite writes — so a `claude-cli` session's agent is spawned for real.
pub fn a_host_running_claude_as(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    claude: &Path,
) -> Host {
    let agents = tddy_session_lifecycle::test_util::coding_agents_with_binaries(
        &tddy_fs_testing::disk_fs(),
        tddy_actions_testing::a_tool_host_with_envs_on(tddy_fs_testing::disk_fs()),
        &[("claude", claude)],
    );
    host_built_with(
        instance_id,
        peers,
        config_mapping_test_user_to(&current_os_user()),
        move |host, _sessions| host.with_coding_agents(agents),
    )
}

/// [`a_host`], whose daemon keeps a project notification log on its notification bus
/// (`#home-inbox` 7/8): publish onto the returned bus to record a notification, as the daemon's
/// publish sites do. The log persists under the host's sessions directory.
#[cfg(feature = "session-stores")]
pub fn a_host_logging_notifications(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
) -> (Host, Arc<SessionNotificationBus>) {
    let bus = Arc::new(std::sync::Mutex::new(None));
    let published_on = Arc::clone(&bus);
    let host = host_built_with(
        instance_id,
        peers,
        test_config(tddy_fs_testing::disk_fs()),
        move |host, sessions| {
            let base = sessions.to_path_buf();
            let log = Arc::new(
                ProjectNotificationLog::open_on(
                    tddy_fs_testing::disk_fs(),
                    &sessions.join("notification-log"),
                    Arc::new(move |_os_user: &str| Some(base.clone())),
                )
                .expect("the notification log opens"),
            );
            let notifications =
                Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(&log)));
            *published_on.lock().unwrap() = Some(Arc::clone(&notifications));
            host.with_session_notification_bus(notifications)
                .with_project_notification_log(log)
        },
    );
    let bus = bus.lock().unwrap().take().expect("the bus was installed");
    (host, bus)
}

/// [`a_host_logging_notifications`], whose daemon also keeps session watches over that log
/// (`#activity-wake` 2/3): an orchestrator's watch tools work, and its answers carry `watchEvents`.
#[cfg(feature = "session-stores")]
pub fn a_host_watching_sessions(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
) -> (Host, Arc<SessionNotificationBus>) {
    let bus = Arc::new(std::sync::Mutex::new(None));
    let published_on = Arc::clone(&bus);
    let host = host_built_with(
        instance_id,
        peers,
        test_config(tddy_fs_testing::disk_fs()),
        move |host, sessions| {
            let base = sessions.to_path_buf();
            let data_dir = sessions.join("notification-log");
            let log = Arc::new(
                ProjectNotificationLog::open_on(
                    tddy_fs_testing::disk_fs(),
                    &data_dir,
                    Arc::new(move |_os_user: &str| Some(base.clone())),
                )
                .expect("the notification log opens"),
            );
            let watches = Arc::new(
                tddy_session_activity::session_watches::SessionWatchStore::open_on(
                    tddy_fs_testing::disk_fs(),
                    &data_dir,
                )
                .expect("the session watches open"),
            );
            let notifications =
                Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(&log)));
            *published_on.lock().unwrap() = Some(Arc::clone(&notifications));
            let watches = Arc::new(LoggedSessionWatches {
                store: watches,
                log: Arc::clone(&log),
            });
            host.with_session_notification_bus(notifications)
                .with_project_notification_log(log)
                .with_session_watches(watches)
        },
    );
    let bus = bus.lock().unwrap().take().expect("the bus was installed");
    (host, bus)
}

/// [`a_host_watching_sessions`], whose daemon also wakes its idle watching orchestrators with
/// `timings` (`#activity-wake` 3/3): the wake trigger rides the bus after the log, and the waker
/// runs on the host's exec-tool handler.
#[cfg(feature = "session-stores")]
pub fn a_host_waking_orchestrators(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
) -> (Host, Arc<SessionNotificationBus>) {
    a_host_waking_orchestrators_with(instance_id, peers, timings, |watches| watches)
}

/// [`a_host_waking_orchestrators`], whose daemon also relays its sessions' notifications to the
/// hosts they concern and takes the ones relayed to it (`n5`, cross-host watches): retrying a host
/// that did not take a batch after `retry`.
#[cfg(feature = "session-stores")]
pub fn a_host_relaying(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
    retry: std::time::Duration,
) -> (Host, Arc<SessionNotificationBus>) {
    a_host_relaying_on_roster(instance_id, peers, Arc::new(TheCommonRoom), timings, retry)
}

/// [`a_host_relaying`], whose daemon routes against `roster` rather than the shared static one —
/// a world where the room lists a host under an id its records do not use.
#[cfg(feature = "session-stores")]
pub fn a_host_relaying_on_roster(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    roster: Arc<dyn EligibleDaemonSource>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
    retry: std::time::Duration,
) -> (Host, Arc<SessionNotificationBus>) {
    a_host_relaying_shaped(
        instance_id,
        instance_id,
        peers,
        test_config(tddy_fs_testing::disk_fs()),
        roster,
        timings,
        retry,
    )
}

/// [`a_host_relaying`]'s shape minus the relay: the daemon holds the fleet's signing identity (it
/// can verify a peer's relay call) but starts no relay of its own, so a follow here is refused —
/// a host that answers its listing yet cannot follow.
/// [`a_host_relaying`]'s shape minus the relay: the daemon holds the fleet's signing identity (it
/// can verify a peer's relay call) but starts no relay of its own, so a follow here is refused —
/// a host that answers its listing yet cannot follow.
#[cfg(feature = "session-stores")]
pub fn a_host_signing_without_relay(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
) -> (Host, Arc<SessionNotificationBus>) {
    let fleet = Arc::clone(peers);
    a_host_waking_orchestrators_shaped(
        a_daemon_shape(
            test_config(tddy_fs_testing::disk_fs()),
            instance_id,
            instance_id,
            Arc::new(TheCommonRoom),
        ),
        peers,
        timings,
        |watches| watches,
        move |host, _sessions| host.with_session_tokens(fleet.a_signing_identity()),
    )
}

/// [`a_host_relaying_on_roster`], in full: the daemon answers the common room under
/// `registered_as`, is configured by `config`, and routes against `roster` — the whole shape a
/// world where a daemon's routing id is not the id its records hold needs.
#[cfg(feature = "session-stores")]
pub fn a_host_relaying_shaped(
    instance_id: &str,
    registered_as: &str,
    peers: &Arc<InProcessPeers>,
    config: tddy_daemon_kernel_config::DaemonConfig,
    roster: Arc<dyn EligibleDaemonSource>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
    retry: std::time::Duration,
) -> (Host, Arc<SessionNotificationBus>) {
    let fleet = Arc::clone(peers);
    let (host, bus) = a_host_waking_orchestrators_shaped(
        a_daemon_shape(config, instance_id, registered_as, roster),
        peers,
        timings,
        |watches| watches,
        move |host, _sessions| host.with_session_tokens(fleet.a_signing_identity()),
    );
    host.daemon.handlers().start_notification_relay(
        host.sessions.path().join("notification-log"),
        tddy_daemon_rpc::exec_tool::notification_relay::RelayTimings { retry },
    );
    (host, bus)
}

/// [`a_host_waking_orchestrators`], whose session watches are leased to a stream for `lease` after
/// its last call (`#activity-wake` 4/5): `WaitSessionWatchEvents` works, and a lapse needs no
/// 15-second wait.
#[cfg(feature = "session-stores")]
pub fn a_host_streaming_watches(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
    lease: std::time::Duration,
) -> (Host, Arc<SessionNotificationBus>) {
    a_host_waking_orchestrators_with(instance_id, peers, timings, move |watches| {
        watches.with_stream_lease_grace(lease)
    })
}

/// [`a_host_waking_orchestrators`], its session watch store shaped by `watches_of`.
#[cfg(feature = "session-stores")]
fn a_host_waking_orchestrators_with(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
    watches_of: impl FnOnce(
            tddy_session_activity::session_watches::SessionWatchStore,
        ) -> tddy_session_activity::session_watches::SessionWatchStore
        + 'static,
) -> (Host, Arc<SessionNotificationBus>) {
    a_host_waking_orchestrators_customised(instance_id, peers, timings, watches_of, |host, _| host)
}

/// [`a_host_waking_orchestrators_with`], with `customise` given the host — and its sessions
/// directory — before its handlers are installed on it.
#[cfg(feature = "session-stores")]
fn a_host_waking_orchestrators_customised(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
    watches_of: impl FnOnce(
            tddy_session_activity::session_watches::SessionWatchStore,
        ) -> tddy_session_activity::session_watches::SessionWatchStore
        + 'static,
    customise: impl FnOnce(DaemonSessionHost, &Path) -> DaemonSessionHost + 'static,
) -> (Host, Arc<SessionNotificationBus>) {
    a_host_waking_orchestrators_on_roster(
        instance_id,
        peers,
        Arc::new(TheCommonRoom),
        timings,
        watches_of,
        customise,
    )
}

/// [`a_host_waking_orchestrators_customised`], whose daemon routes against `roster` rather than
/// the shared static one — a world where the room's membership is not the static three.
#[cfg(feature = "session-stores")]
fn a_host_waking_orchestrators_on_roster(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    roster: Arc<dyn EligibleDaemonSource>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
    watches_of: impl FnOnce(
            tddy_session_activity::session_watches::SessionWatchStore,
        ) -> tddy_session_activity::session_watches::SessionWatchStore
        + 'static,
    customise: impl FnOnce(DaemonSessionHost, &Path) -> DaemonSessionHost + 'static,
) -> (Host, Arc<SessionNotificationBus>) {
    a_host_waking_orchestrators_shaped(
        a_daemon_shape(
            test_config(tddy_fs_testing::disk_fs()),
            instance_id,
            instance_id,
            roster,
        ),
        peers,
        timings,
        watches_of,
        customise,
    )
}

/// [`a_host_waking_orchestrators_on_roster`], in full: the daemon answers the common room under
/// the shape's `registered_as`, is configured by the shape's config, and routes against the
/// shape's roster.
#[cfg(feature = "session-stores")]
fn a_host_waking_orchestrators_shaped(
    shape: DaemonShape,
    peers: &Arc<InProcessPeers>,
    timings: tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings,
    watches_of: impl FnOnce(
            tddy_session_activity::session_watches::SessionWatchStore,
        ) -> tddy_session_activity::session_watches::SessionWatchStore
        + 'static,
    customise: impl FnOnce(DaemonSessionHost, &Path) -> DaemonSessionHost + 'static,
) -> (Host, Arc<SessionNotificationBus>) {
    let bus = Arc::new(std::sync::Mutex::new(None));
    let published_on = Arc::clone(&bus);
    let cues = Arc::new(std::sync::Mutex::new(None));
    let cues_out = Arc::clone(&cues);
    let (host, _routing_id) = host_built_on_roster_named(shape, peers, move |host, sessions| {
        let base = sessions.to_path_buf();
        let data_dir = sessions.join("notification-log");
        let log = Arc::new(
            ProjectNotificationLog::open_on(
                tddy_fs_testing::disk_fs(),
                &data_dir,
                Arc::new(move |_os_user: &str| Some(base.clone())),
            )
            .expect("the notification log opens"),
        );
        let watches = Arc::new(LoggedSessionWatches {
            store: Arc::new(watches_of(
                tddy_session_activity::session_watches::SessionWatchStore::open_on(
                    tddy_fs_testing::disk_fs(),
                    &data_dir,
                )
                .expect("the session watches open"),
            )),
            log: Arc::clone(&log),
        });
        let (trigger, wake_cues) = tddy_daemon_rpc::exec_tool::watch_wake::WakeTrigger::channel();
        *cues_out.lock().unwrap() = Some(wake_cues);
        let notifications = Arc::new(
            SessionNotificationBus::new()
                .with_subscriber(Arc::clone(&log))
                .with_subscriber(Arc::new(trigger)),
        );
        *published_on.lock().unwrap() = Some(Arc::clone(&notifications));
        customise(
            host.with_session_notification_bus(notifications)
                .with_project_notification_log(log)
                .with_session_watches(watches),
            sessions,
        )
    });
    let wake_cues = cues
        .lock()
        .unwrap()
        .take()
        .expect("the trigger was registered");
    host.daemon.handlers().start_watch_waker(wake_cues, timings);
    let bus = bus.lock().unwrap().take().expect("the bus was installed");
    (host, bus)
}

/// [`a_host`], whose daemon's notification bus records everything published on it
/// (`#home-inbox` 11/11): what an agent's `NotifyOperator` reached.
#[cfg(feature = "session-stores")]
pub fn a_host_recording_notifications(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
) -> (Host, Arc<RecordingSessionNotificationSubscriber>) {
    let recorded = Arc::new(RecordingSessionNotificationSubscriber::new());
    let subscriber = Arc::clone(&recorded);
    let host = host_built_with(
        instance_id,
        peers,
        test_config(tddy_fs_testing::disk_fs()),
        move |host, _sessions| {
            host.with_session_notification_bus(Arc::new(
                SessionNotificationBus::new().with_subscriber(subscriber),
            ))
        },
    );
    (host, recorded)
}

fn host_built_with(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    config: tddy_daemon_kernel_config::DaemonConfig,
    customise: impl FnOnce(DaemonSessionHost, &Path) -> DaemonSessionHost,
) -> Host {
    host_built_on_roster(
        instance_id,
        peers,
        config,
        Arc::new(TheCommonRoom),
        customise,
    )
}

/// [`host_built_with`], whose daemon routes against `roster` rather than the shared static one,
/// and is registered in `peers` under `registered_as` — the id it answers the common room under,
/// which need not be the id it is configured with.
fn host_built_on_roster(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    config: tddy_daemon_kernel_config::DaemonConfig,
    roster: Arc<dyn EligibleDaemonSource>,
    customise: impl FnOnce(DaemonSessionHost, &Path) -> DaemonSessionHost,
) -> Host {
    host_built_on_roster_named(
        a_daemon_shape(config, instance_id, instance_id, roster),
        peers,
        customise,
    )
    .0
}

/// [`host_built_on_roster`], returning the routing id the daemon answers the common room under —
/// which a daemon minting one per run (`daemon_instance_id_append_startup_timestamp`) keeps to
/// itself otherwise.
fn host_built_on_roster_named(
    shape: DaemonShape,
    peers: &Arc<InProcessPeers>,
    customise: impl FnOnce(DaemonSessionHost, &Path) -> DaemonSessionHost,
) -> (Host, String) {
    let config = shape.configured();
    let routing_id =
        tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config(&config);
    let sessions = tempfile::tempdir().unwrap();
    let this_repo = a_repo_with_origin();
    let other_repo = a_repo_with_origin();
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        &sessions.path().join("projects"),
        &[
            a_project(THIS_PROJECT, this_repo.path()),
            a_project(OTHER_PROJECT, other_repo.path()),
        ],
    )
    .unwrap();
    let terminals = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let sessions_path = sessions.path().to_path_buf();
    let daemon = Arc::new(daemon_over_customised(
        config,
        &shape.instance_id,
        sessions.path(),
        Arc::clone(peers),
        shape.roster,
        Arc::clone(&terminals),
        |host| customise(host, &sessions_path),
    ));
    peers.register(&shape.registered_as, Arc::clone(&daemon));
    (
        Host {
            daemon,
            terminals,
            sessions,
            _repos: (this_repo, other_repo),
        },
        routing_id,
    )
}

/// [`host_built_with`], with the daemon's project-home tools answering host questions from
/// a host service over `operator_home`, attached before the daemon serves anything.
#[cfg(feature = "real-worktrees")]
fn host_built_with_host_service(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    config: tddy_daemon_kernel_config::DaemonConfig,
    operator_home: PathBuf,
    customise: impl FnOnce(DaemonSessionHost, &Path) -> DaemonSessionHost,
) -> Host {
    let sessions = tempfile::tempdir().unwrap();
    let this_repo = a_repo_with_origin();
    let other_repo = a_repo_with_origin();
    write_projects_on(
        &tddy_fs_testing::DiskFs,
        &sessions.path().join("projects"),
        &[
            a_project(THIS_PROJECT, this_repo.path()),
            a_project(OTHER_PROJECT, other_repo.path()),
        ],
    )
    .unwrap();
    let terminals = Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs()));
    let sessions_path = sessions.path().to_path_buf();
    let mut service_config = config.clone();
    service_config.daemon_instance_id = Some(instance_id.to_string());
    let host_service = a_host_service_over(&service_config, sessions.path(), operator_home);
    let daemon = Arc::new(daemon_over_with_host_service(
        DaemonShape {
            config,
            instance_id: instance_id.to_string(),
            registered_as: instance_id.to_string(),
            roster: Arc::new(TheCommonRoom),
        },
        sessions.path(),
        Arc::clone(peers),
        Arc::clone(&terminals),
        |host| customise(host, &sessions_path),
        Some(host_service),
    ));
    peers.register(instance_id, Arc::clone(&daemon));
    Host {
        daemon,
        terminals,
        sessions,
        _repos: (this_repo, other_repo),
    }
}

/// [`a_host_watching_sessions`], whose daemon also keeps automations (`#automations` 2/4): what
/// `automations` opens in a directory under the host's data directory, installed on the host the
/// automation tools and the engine read.
#[cfg(feature = "session-stores")]
pub fn a_host_running_automations(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    automations: impl FnOnce(&Path) -> Arc<dyn HostAutomations>,
) -> (Host, Arc<SessionNotificationBus>) {
    let bus = Arc::new(std::sync::Mutex::new(None));
    let published_on = Arc::clone(&bus);
    let host = host_built_with(
        instance_id,
        peers,
        test_config(tddy_fs_testing::disk_fs()),
        move |host, sessions| {
            let base = sessions.to_path_buf();
            let data_dir = sessions.join("notification-log");
            let log = Arc::new(
                ProjectNotificationLog::open_on(
                    tddy_fs_testing::disk_fs(),
                    &data_dir,
                    Arc::new(move |_os_user: &str| Some(base.clone())),
                )
                .expect("the notification log opens"),
            );
            let automations = automations(&sessions.join("automations"));
            let notifications =
                Arc::new(SessionNotificationBus::new().with_subscriber(Arc::clone(&log)));
            *published_on.lock().unwrap() = Some(Arc::clone(&notifications));
            host.with_session_notification_bus(notifications)
                .with_project_notification_log(log)
                .with_automations(automations)
        },
    );
    let bus = bus.lock().unwrap().take().expect("the bus was installed");
    (host, bus)
}

/// A host whose daemon records metrics into `store` (`#bounds` 12/13).
pub fn a_host_recording_metrics(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    store: Arc<dyn tddy_metrics_store_api::api::MetricHistory>,
) -> Host {
    host_built_with(
        instance_id,
        peers,
        test_config(tddy_fs_testing::disk_fs()),
        move |host, _sessions| host.with_metrics_store(store),
    )
}

/// [`a_host_configured`], whose daemon captures an agent that outlives its grace with `capturer`
/// (`#hard-stop` 2/5).
pub fn a_host_capturing_with(
    instance_id: &str,
    peers: &Arc<InProcessPeers>,
    config: tddy_daemon_kernel_config::DaemonConfig,
    capturer: Arc<dyn tddy_process_capture_api::api::AgentCapturer>,
) -> Host {
    host_built_with(instance_id, peers, config, move |host, _sessions| {
        host.with_agent_capturer(capturer)
    })
}
