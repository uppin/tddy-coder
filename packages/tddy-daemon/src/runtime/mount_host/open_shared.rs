use crate::runtime::build_context::BuildContext;
use crate::runtime::mount::Shared;

use crate::runtime::mount_host::RegisteredSubscriber;
use crate::runtime::*;

impl BuildContext {
    pub(in crate::runtime) async fn open_shared(
        &self,
        sessions_base_resolver: &tddy_daemon_kernel::SessionsBaseResolver,
    ) -> anyhow::Result<Shared> {
        let config = &self.config;
        let tddy_data_dir = &self.identity.keys.tddy_data_dir;
        // This daemon's model registry: the providers it talks to, their models, and the
        // assistants composed from them. Opened before ConnectionService so an assistant is
        // listed by `ListAgents` as a selectable `--agent`.
        // The coding agents this host's `--agent` answers to (built-ins and `<tddyhome>/tools`), so
        // an assistant cannot take the name of any of them.
        let reserved_coding_agent_ids =
            tddy_coder::agent_registry_cli::reserved_agent_ids(self.coding_agents.agents());
        let model_registry = Arc::new(
            tddy_model_registry::ModelRegistryStore::open_on(
                &tddy_data_dir.join("models.db"),
                &tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(config),
                // The same directory `DaemonSessionHost` resolves YAML defs from, so an
                // assistant cannot be created under a name one of them already answers to.
                &tddy_data_dir.join("agents"),
                std::sync::Arc::new(tddy_fs::DiskFs),
                // The same source the session host resolves those defs through, so this guard
                // and the resolver never disagree about what a name means.
                std::sync::Arc::new(tddy_discovery::agent_def::DirectoryAgentDefs),
            )
            .await?
            .reserving_agent_ids(config.allowed_agents().iter().map(|a| a.id.clone()))
            .reserving_coding_agent_ids(reserved_coding_agent_ids),
        );
        // The project notification log the project-home inbox tools read: every attention
        // notification of a project's sessions, kept across restarts. Opened before the bus, which
        // it is registered on, so nothing published after the bus is assembled goes unrecorded.
        let project_notification_log = Arc::new(
            tddy_session_activity::project_notification_log::ProjectNotificationLog::open_on(
                std::sync::Arc::new(tddy_fs::DiskFs),
                tddy_data_dir,
                Arc::clone(sessions_base_resolver),
            )?,
        );
        // The daemon's session-notification bus: the operator channel (Telegram's, on a daemon
        // that has one) takes the attention-worthy events from the activity-status path, and
        // `StreamSessionNotifications` relays every event to the browsers driving the drawer's
        // indicators. Assembled here because `DaemonSessionHost::new` installs no bus of its own,
        // and because the stream subscriber must be the very one the RPC handler subscribes to.
        let (wake_trigger, wake_cues) =
            tddy_daemon_rpc::exec_tool::watch_wake::WakeTrigger::channel();
        // The automations engine is fed the became_idle records the log keeps (`#automations` 2/4);
        // registered after the log, so a release reads a record the log already holds.
        let (automation_trigger, automation_cues) =
            tddy_daemon_rpc::exec_tool::automation_runner::AutomationTrigger::channel(
                std::sync::Arc::new(tddy_fs::DiskFs),
                Arc::clone(sessions_base_resolver),
            );
        // One registry for the whole daemon: the followers the re-attached target
        // chains register into, whose shell and worktree a posted message for a
        // followed target session is delivered through (#host-launch 4/5). Built here —
        // before the bus that carries its subscriber below and the host that owns it —
        // so both share this one.
        let target_hook_followers =
            tddy_agent_launch::remote_hook_follower::RemoteHookFollowers::new();
        // Records each session's lifecycle on its work item (`#queue-truth` 1/12). The changes it
        // makes are announced on the bus below, which is attached to them once it is built.
        let queue_activity_bus =
            Arc::new(tddy_session_lifecycle::queue_state_sync::SharedBus::default());
        let queue_lifecycle = Arc::new(
            tddy_session_lifecycle::queue_state_sync::SessionLifecycleSubscriber::new(
                queue_lifecycle_recorders(
                    Arc::clone(sessions_base_resolver),
                    Arc::clone(&queue_activity_bus),
                ),
            ),
        );
        let session_notification_bus = {
            let bus = tddy_session_lifecycle::session_notifications::SessionNotificationBus::new()
                .with_subscriber(Arc::new(
                    tddy_session_lifecycle::session_notifications::OperatorChannelSubscriber::new(
                        self.operator_channel(),
                    ),
                ));
            let bus = bus.with_subscriber(Arc::new(
                tddy_session_lifecycle::session_notification_subscribers::SessionNotificationStreamSubscriber::new(),
            ));
            // Messages posted for a followed target session land in its worktree
            // messages file, where its `tddy-tools monitor` prints them.
            let bus = bus.with_subscriber(Arc::new(
                tddy_agent_launch::target_messages::TargetInboxSubscriber::new(
                    target_hook_followers.clone(),
                ),
            ));
            let bus = bus.with_subscriber(Arc::clone(&project_notification_log));
            // After the log, so a wake reads a record the log already holds.
            let bus = bus.with_subscriber(Arc::new(wake_trigger));
            let bus = bus.with_subscriber(Arc::new(automation_trigger));
            let bus = bus.with_subscriber(Arc::clone(&queue_lifecycle));
            // The subscribers an embedding host registered, after both built-ins in registration order.
            let bus = self
                .options
                .notification_subscribers
                .iter()
                .fold(bus, |bus, registered| {
                    bus.with_subscriber(Arc::new(RegisteredSubscriber(Arc::clone(registered))))
                });
            Arc::new(bus)
        };
        let session_notification_publisher: Arc<
            dyn tddy_session_activity::api::notification_publisher::NotificationPublisher<
                tddy_daemon_kernel::session_notification::SessionNotification,
            >,
        > = session_notification_bus.clone();
        queue_activity_bus.attach(&session_notification_publisher);
        // The session liveness the watchers on a timer prune by, and the codebase-connection
        // watcher built on it: one answer to "which sessions are live", shared with the trunk
        // watch the host drives below.
        let session_liveness =
            Arc::new(tddy_session_lifecycle::connection_service::HostLiveness::new());
        let codebase_connections =
            tddy_session_lifecycle::connection_service::a_codebase_connection_watcher(
                Arc::clone(&session_notification_bus),
                Arc::clone(&session_liveness),
            );
        // One registry for the whole daemon. `ConnectionService` streams and answers prompts;
        // `ScreenSharingService` raises them for a desktop password. A prompt raised on one
        // instance and answered on another is a question nobody can answer, so both are handed
        // this one.
        // The publisher it tells about its prompts puts a session's pending key passphrase on the
        // session-notification bus, so the owner's inbox and Desktop hear of it wherever they are.
        let host_prompts: Arc<dyn tddy_session_lifecycle::host_prompts::HostPromptRegistry> = {
            let os_user_config = self.config.clone();
            let passphrase_notices =
                tddy_session_lifecycle::passphrase_notices::PassphraseNoticePublisher::new(
                    std::sync::Arc::new(tddy_fs::DiskFs),
                    Arc::clone(&session_notification_bus),
                    Arc::new(move |github_user: &str| {
                        os_user_config.os_user_for_github(github_user)
                    }),
                    Arc::clone(sessions_base_resolver),
                    Some(self.coding_agents.agents_shared()),
                    tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(&self.config),
                );
            Arc::new(
                tddy_session_lifecycle::host_prompts::InMemoryHostPromptRegistry::new()
                    .with_lifecycle_sink(Arc::new(passphrase_notices)),
            )
        };
        Ok(Shared {
            model_registry,
            session_notification_bus,
            target_hook_followers,
            project_notification_log,
            session_watches: open_session_watches(tddy_data_dir)?,
            session_liveness,
            codebase_connections,
            wake_cues: std::sync::Mutex::new(Some(wake_cues)),
            automation_cues: std::sync::Mutex::new(Some(automation_cues)),
            host_prompts,
        })
    }
}

/// The orchestrators' session watches, kept per project beside the notification log they read
/// (`#activity-wake` 2/3).
fn open_session_watches(
    tddy_data_dir: &std::path::Path,
) -> anyhow::Result<Arc<tddy_session_activity::session_watches::SessionWatchStore>> {
    Ok(Arc::new(
        tddy_session_activity::session_watches::SessionWatchStore::open_on(
            std::sync::Arc::new(tddy_fs::DiskFs),
            tddy_data_dir,
        )?,
    ))
}

/// What records the lifecycles of an OS user's sessions on their work items: the queue's door over
/// that user's sessions directory, announcing on `bus`, and the resolver that finds a session's item
/// there. `None` for a user with no sessions base.
fn queue_lifecycle_recorders(
    sessions_base_resolver: tddy_daemon_kernel::SessionsBaseResolver,
    bus: Arc<tddy_session_lifecycle::queue_state_sync::SharedBus>,
) -> tddy_session_lifecycle::queue_state_sync::LifecycleRecorders {
    use tddy_session_lifecycle::queue_state_sync::{ChangesetItemResolver, QueueActivityPublisher};
    use tddy_work_queue::api::state_sync::SessionLifecycleRecorder;
    use tddy_work_queue::state_sync::{QueueLifecycleSync, StoreStateSync};

    Arc::new(move |os_user: &str| {
        let sessions_base = sessions_base_resolver(os_user)?;
        let fs: Arc<dyn tddy_fs_contract::Fs> = Arc::new(tddy_fs::DiskFs);
        let door = StoreStateSync::new(
            tddy_changeset_api::api::session_work_queue::SessionWorkQueues::with_fs(
                sessions_base.join("sessions"),
                Arc::clone(&fs),
            ),
            Arc::new(QueueActivityPublisher::new(Arc::clone(&bus), os_user)),
            Arc::new(tddy_daemon_kernel::now_unix_ms),
        );
        let resolver = ChangesetItemResolver::new(fs, sessions_base);
        let recorder = QueueLifecycleSync::new(Arc::new(door), Arc::new(resolver));
        Some(Arc::new(recorder) as Arc<dyn SessionLifecycleRecorder>)
    })
}
