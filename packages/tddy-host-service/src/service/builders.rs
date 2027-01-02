use super::HostServiceImpl;

use crate::{
    host_registry::{FileHostRegistry, HostRegistry},
    host_tooling::SubprocessHostToolingProbe,
    host_tooling_cache::ToolingKey,
};

use crate::host_tooling::HostTooling;

use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;

use std::time::Duration;

use crate::host_stats::HostStats;

use crate::ssh_agent_add::SshAgentKeyAdder;

use crate::host_keypair::HostKeypair;

use crate::host_tooling::HostToolingProbe;

use crate::host_prompts::HostPromptRegistry;

use tddy_task_idle::IdleTimeoutTracker;

use tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom;

use crate::multi_host::EligibleDaemonSource;

use super::HOST_DISK_INTERVAL;

use super::HOST_CPU_INTERVAL;

use crate::host_stats::SysinfoHostStats;

use std::sync::atomic::AtomicUsize;

use crate::host_tooling_cache::SystemClock;

use super::HOST_TOOLING_CACHE_TTL;

use crate::host_tooling_cache::ToolingCache;

use crate::multi_host::LocalOnlyEligibleDaemonSource;

use std::sync::Arc;

use tddy_daemon_kernel_api::api::SessionUserResolver;

use tddy_daemon_kernel_config::DaemonConfig;

impl HostServiceImpl {
    /// A service wired to this host's own real registry, probe, prompt feed, agent and stats.
    ///
    /// Every one of those is replaceable through a `with_*` builder; the defaults are here so the
    /// daemon's wiring layer states only what it overrides, and so a caller cannot forget one and
    /// get a service that silently answers about nothing.
    pub fn new(
        config: DaemonConfig,
        tddy_data_dir: &std::path::Path,
        user_resolver: SessionUserResolver,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        let registry_dir = crate::host_registry::host_registry_dir(tddy_data_dir);
        Self {
            // This machine, named the way its own configuration names it — not by its hostname,
            // which is merely the default when no `daemon_instance_id` is set.
            eligible_daemon_source: Arc::new(LocalOnlyEligibleDaemonSource::for_config(&config)),
            common_room_livekit_room: None,
            idle_tracker: None,
            host_registry: Arc::new(FileHostRegistry::with_fs(
                registry_dir.clone(),
                Arc::clone(&fs),
            )),
            // Given this daemon's own configuration, not a default one: the desktop block's
            // bridge-availability flag is an existence check on the path `screen_sharing` resolves
            // to, and an operator who set that path explicitly must have it checked.
            // The daemon replaces this reader and `host_user_files` with ones that run programs.
            host_tooling: Arc::new(SubprocessHostToolingProbe::for_config(
                &config,
                Arc::clone(&fs),
                Arc::new(crate::no_user_processes::NoUserProcesses),
            )),
            host_tooling_cache: Arc::new(ToolingCache::new(
                HOST_TOOLING_CACHE_TTL,
                Arc::new(SystemClock),
            )),
            host_prompts: Arc::new(crate::host_prompts::InMemoryHostPromptRegistry::new()),
            // Alongside the host registry, so the pin file the store answers peers' prompts
            // under survives with the rest of this daemon's data (`#vault-prompt` 4/5).
            host_key_pins: Arc::new(crate::host_key_pins::HostKeyPins::with_fs(
                tddy_data_dir,
                Arc::clone(&fs),
            )),
            peer_prompts: Arc::new(crate::peer_prompt_follow::PeerPromptCache::default()),
            peer_key_releases: tokio::sync::broadcast::channel(16).0,
            // Alongside the host registry, and generated on first use rather than here: a host
            // whose operator never adds a key never pays for an RSA keygen.
            host_keypair: Arc::new(crate::host_keypair::FileHostKeypair::with_fs(
                registry_dir,
                Arc::clone(&fs),
            )),
            ssh_agent_key_adder: Arc::new(crate::ssh_agent_add::WireProtocolAgentKeyAdder::new(
                Arc::clone(&fs),
            )),
            host_user_files: Arc::new(crate::host_private_key::SpawnedHostUserFiles::new(
                Arc::clone(&fs),
                Arc::new(crate::no_user_processes::NoUserProcesses),
            )),
            prompt_pumps: Arc::new(AtomicUsize::new(0)),
            host_stats: Arc::new(SysinfoHostStats::new(
                crate::host_stats::resolve_default_project_dir(&config),
            )),
            // A daemon that hands in neither answers every Coder listing FAILED, saying so.
            coder_credentials: Arc::new(crate::coder_workspaces::CoderNotWired),
            coder_workspaces: Arc::new(crate::coder_workspaces::CoderNotWired),
            derived_host_sources: Vec::new(),
            coder_accounts: Arc::new(crate::coder_derived_hosts::NoCoderAccounts),
            host_cpu_interval: HOST_CPU_INTERVAL,
            host_disk_interval: HOST_DISK_INTERVAL,
            host_lifecycles: None,
            tasks: None,
            host_roster: Arc::new(crate::host_roster_port::NoHostRoster),
            filesystem_space: None,
            user_resolver,
            caller_resolver: None,
            deploy_grants: None,
            deploy_profiles: None,
            deploy_assignments: None,
            config,
        }
    }

    /// Route against the live common-room roster instead of this machine alone.
    #[must_use]
    pub fn with_eligible_daemon_source(mut self, source: Arc<dyn EligibleDaemonSource>) -> Self {
        self.eligible_daemon_source = source;
        self
    }

    /// The common room a forwarded call travels through. It carries its own deadline, so build it
    /// with the same config this service was given.
    #[must_use]
    pub fn with_common_room(mut self, room: CommonRoom) -> Self {
        self.common_room_livekit_room = Some(room);
        self
    }

    /// Count host RPCs as activity for relay mode's idle timer.
    #[must_use]
    pub fn with_idle_tracker(mut self, tracker: Arc<IdleTimeoutTracker>) -> Self {
        self.idle_tracker = Some(tracker);
        self
    }

    /// Tell the host prompt handlers who holds a token, so that only an operator's own credential
    /// reads, answers or raises a host prompt (`#key-unlock` 3/7). An agent's or a relay's token
    /// is refused.
    #[must_use]
    pub fn with_caller_resolver(
        mut self,
        caller_resolver: tddy_daemon_kernel_api::api::SessionCallerResolver,
    ) -> Self {
        self.caller_resolver = Some(caller_resolver);
        self
    }

    /// The grants behind `GrantDeployProfile`, `ListCrossHostGrants` and `RevokeCrossHostGrant`
    /// (builder; `#remote-deploy` 1/8).
    #[must_use]
    pub fn with_deploy_grants(
        mut self,
        grants: Arc<dyn crate::deploy_grants::DeployGrants>,
    ) -> Self {
        self.deploy_grants = Some(grants);
        self
    }

    /// The store behind `List/Get/Put/DeleteDeployProfile` (builder; `#remote-deploy` 2/8).
    #[must_use]
    pub fn with_deploy_profiles(
        mut self,
        profiles: Arc<dyn tddy_deploy_api::api::ProfileStore>,
    ) -> Self {
        self.deploy_profiles = Some(profiles);
        self
    }

    /// The store behind `List/SetSessionDeployProfiles` (builder; `#remote-deploy` 4/8).
    #[must_use]
    pub fn with_deploy_assignments(
        mut self,
        assignments: Arc<dyn tddy_deploy_api::api::AssignmentStore>,
    ) -> Self {
        self.deploy_assignments = Some(assignments);
        self
    }

    /// Share **one** registry with everything else that raises or answers a host prompt.
    ///
    /// A prompt raised on one instance and answered on another is a question nobody can answer, so
    /// the screen-sharing service that raises one for a desktop password is handed this same one.
    #[must_use]
    pub fn with_host_prompts(mut self, host_prompts: Arc<dyn HostPromptRegistry>) -> Self {
        self.host_prompts = host_prompts;
        self
    }

    /// Pin the prompt keys peers publish in `pins` (builder; `#vault-prompt` 4/5): the store
    /// encrypts a peer's answer only under a key that stands first-sight or matching there.
    #[must_use]
    pub fn with_host_key_pins(mut self, pins: Arc<crate::host_key_pins::HostKeyPins>) -> Self {
        self.host_key_pins = pins;
        self
    }

    #[must_use]
    pub fn with_host_registry(mut self, host_registry: Arc<dyn HostRegistry>) -> Self {
        self.host_registry = host_registry;
        self
    }

    #[must_use]
    pub fn with_host_tooling(mut self, host_tooling: Arc<dyn HostToolingProbe>) -> Self {
        self.host_tooling = host_tooling;
        self
    }

    #[must_use]
    pub fn with_host_keypair(mut self, host_keypair: Arc<dyn HostKeypair>) -> Self {
        self.host_keypair = host_keypair;
        self
    }

    #[must_use]
    pub fn with_ssh_agent_key_adder(mut self, adder: Arc<dyn SshAgentKeyAdder>) -> Self {
        self.ssh_agent_key_adder = adder;
        self
    }

    #[must_use]
    pub fn with_host_user_files(
        mut self,
        files: Arc<dyn crate::host_private_key::HostUserFiles>,
    ) -> Self {
        self.host_user_files = files;
        self
    }

    #[must_use]
    pub fn with_host_stats(mut self, host_stats: Arc<dyn HostStats>) -> Self {
        self.host_stats = host_stats;
        self
    }

    /// Read Coder accounts from the daemon's vaults.
    #[must_use]
    pub fn with_coder_credentials(
        mut self,
        credentials: Arc<dyn crate::coder_workspaces::CoderCredentialSource>,
    ) -> Self {
        self.coder_credentials = credentials;
        self
    }

    /// Ask Coder deployments for their workspaces through `workspaces`.
    #[must_use]
    pub fn with_coder_workspaces(
        mut self,
        workspaces: Arc<dyn crate::coder_workspaces::CoderWorkspaceSource>,
    ) -> Self {
        self.coder_workspaces = workspaces;
        self
    }

    /// Serve host lifecycles through `resolver`.
    #[must_use]
    pub fn with_host_lifecycles(
        mut self,
        resolver: Arc<dyn crate::host_lifecycle::HostLifecycleResolver>,
    ) -> Self {
        self.host_lifecycles = Some(resolver);
        self
    }

    /// Measure this host's disk through `probe`.
    #[must_use]
    pub fn with_filesystem_space(
        mut self,
        probe: Arc<dyn tddy_worktree_service_api::api::filesystem_space::FilesystemSpaceProbe>,
    ) -> Self {
        self.filesystem_space = Some(probe);
        self
    }

    /// Serve the hosts-roster RPCs through `roster`.
    #[must_use]
    pub fn with_host_roster(
        mut self,
        roster: Arc<dyn crate::host_roster_port::HostRosterPort>,
    ) -> Self {
        self.host_roster = roster;
        self
    }

    /// Spawn host start/stop tasks into `registry` (the daemon's shared one).
    #[must_use]
    pub fn with_tasks(mut self, tasks: std::sync::Arc<dyn tddy_task_api::api::Tasks>) -> Self {
        self.tasks = Some(tasks);
        self
    }

    /// Register an extra kind of derived host, asked after the SSH-config source.
    #[must_use]
    pub fn with_derived_host_source(
        mut self,
        source: Arc<dyn crate::derived_hosts::DerivedHostSource>,
    ) -> Self {
        self.derived_host_sources.push(source);
        self
    }

    /// List each signed-in person's Coder accounts from the daemon's vaults, so their workspaces
    /// are offered as derived hosts.
    #[must_use]
    pub fn with_coder_accounts(
        mut self,
        accounts: Arc<dyn crate::coder_derived_hosts::CoderAccountSource>,
    ) -> Self {
        self.coder_accounts = accounts;
        self
    }

    /// Sample faster than production does, so a test observes a second tick without waiting for it.
    #[must_use]
    pub fn with_host_stats_intervals(mut self, cpu: Duration, disk: Duration) -> Self {
        self.host_cpu_interval = cpu;
        self.host_disk_interval = disk;
        self
    }

    /// The host keypair this service publishes on its prompts — the public half a browser encrypts
    /// an answer under, and the only private half able to read one back.
    #[must_use]
    pub fn host_keypair(&self) -> Arc<dyn HostKeypair> {
        Arc::clone(&self.host_keypair)
    }

    /// The prompt registry this service streams and answers.
    #[must_use]
    pub fn host_prompts(&self) -> Arc<dyn HostPromptRegistry> {
        Arc::clone(&self.host_prompts)
    }

    /// The pins the store answers peers' prompts under (`#vault-prompt` 4/5).
    #[must_use]
    pub fn host_key_pins(&self) -> Arc<crate::host_key_pins::HostKeyPins> {
        Arc::clone(&self.host_key_pins)
    }

    /// The peers' prompts the follow tasks have heard, keyed `(peer, prompt_id)`.
    pub(crate) fn peer_prompt_cache(&self) -> Arc<crate::peer_prompt_follow::PeerPromptCache> {
        Arc::clone(&self.peer_prompts)
    }

    /// A release of a peer's changed key, for the follow tasks to re-issue under.
    pub(crate) fn peer_key_release_sender(
        &self,
    ) -> tokio::sync::broadcast::Sender<crate::peer_prompt_follow::PeerKeyRelease> {
        self.peer_key_releases.clone()
    }

    /// The common room peer calls travel over, when this daemon has peers.
    pub(crate) fn common_room(
        &self,
    ) -> Option<tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom> {
        self.common_room_livekit_room.clone()
    }

    /// The routing id this service answers to — what a caller puts in `daemon_instance_id` to
    /// address *this* host rather than a peer.
    ///
    /// Already part of the contract: `GetHostTooling` stamps its response with it, so a caller that
    /// has to name this host has to be able to ask for the same string the response carries.
    #[must_use]
    pub fn local_instance_id(&self) -> String {
        local_instance_id_for_config(&self.config)
    }

    /// `os_user`'s tooling on this host, served from the cache when a probe for the same
    /// (host, OS user, GitHub host) ran within the TTL, or shared with one already running.
    ///
    /// An empty `github_hostname` is the protocol's spelling for "none named". The probe shells
    /// out and waits, so it runs on the blocking pool rather than parking a runtime worker for
    /// however long `gh` takes to reach the network.
    pub(crate) async fn cached_tooling(
        &self,
        local_instance_id: &str,
        os_user: &str,
        github_hostname: &str,
    ) -> Result<HostTooling, String> {
        let github_hostname = Some(github_hostname.to_string()).filter(|h| !h.is_empty());
        let key = ToolingKey::new(local_instance_id, os_user, github_hostname.clone());
        let probe = Arc::clone(&self.host_tooling);
        let probed_user = os_user.to_string();
        self.host_tooling_cache
            .get_or_probe(key, move || async move {
                tokio::task::spawn_blocking(move || {
                    probe.probe(&probed_user, github_hostname.as_deref())
                })
                .await
                .map_err(|e| format!("host tooling probe panicked: {e}"))
            })
            .await
    }

    /// How many `StreamHostPrompts` pumps are running right now.
    ///
    /// A leaked pump is invisible from the outside — the feed is silent by design — so this is what
    /// a test asserts against after dropping a subscriber.
    #[must_use]
    pub fn pending_prompt_pump_count(&self) -> usize {
        self.prompt_pumps.load(std::sync::atomic::Ordering::SeqCst)
    }
}
