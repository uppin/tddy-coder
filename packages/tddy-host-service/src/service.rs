//! `host.HostService` — the RPCs a browser asks a *machine* about.
//!
//! Every method here is addressed by `daemon_instance_id`, and five of them are routed before the
//! caller is even authenticated. That ordering is the whole design: a host's tooling, the prompts
//! it raises and the keys it can be given are facts about **one machine**, and a daemon that
//! answered them locally would hand back its own answer wearing the addressed host's name — a wrong
//! answer that reads exactly like a right one. Routing first also means a peer's user mapping is
//! never this daemon's to judge; the daemon that serves the call verifies the token itself.

use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;

use tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom;
use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::host::{
    AddHostKeyRequest, AddHostKeyResponse, AnswerHostPromptRequest, AnswerHostPromptResponse,
    GetHostToolingRequest, GetHostToolingResponse, HostService, ListCoderWorkspacesRequest,
    ListCoderWorkspacesResponse, ListDerivedHostsRequest, ListDerivedHostsResponse,
    ListEligibleDaemonsRequest, ListEligibleDaemonsResponse, ListHostKeyCandidatesRequest,
    ListHostKeyCandidatesResponse, ListKnownHostsRequest, ListKnownHostsResponse,
    ListSshConfigHostsRequest, ListSshConfigHostsResponse, StreamHostPromptsRequest,
    StreamHostStatsRequest,
};
use tddy_service_interface::proto::host::{
    AddRosterHostRequest, AddRosterHostResponse, GetHostDiskRequest, GetHostDiskResponse,
    GetHostLaunchScriptExampleRequest, GetHostLaunchScriptExampleResponse,
    GetHostLaunchScriptsRequest, GetHostLaunchScriptsResponse, GetHostLifecycleRequest,
    GetHostLifecycleResponse, GetHostWorktreeLaunchScriptsRequest,
    GetHostWorktreeLaunchScriptsResponse, HostLifecycleOpRequest, HostLifecycleOpResponse,
    HostRosterEvent, InstallHostLaunchScriptsRequest, InstallHostLaunchScriptsResponse,
    ListHostRosterRequest, ListHostRosterResponse, ProbeHostLaunchScriptsRequest,
    ProbeHostLaunchScriptsResponse, PutHostLaunchScriptRequest, PutHostLaunchScriptResponse,
    PutHostWorktreeLaunchScriptRequest, PutHostWorktreeLaunchScriptResponse,
    RemoveRosterHostRequest, RemoveRosterHostResponse, WatchHostRosterRequest,
};
use tddy_service_interface::proto::host::{
    CancelHostShutdownRequest, ExtendHostShutdownRequest, HostShutdownResponse,
    SetHostShutdownRequest,
};
use tddy_service_interface::proto::host::{
    DeleteDeployProfileRequest, DeleteDeployProfileResponse, GetDeployProfileRequest,
    GetDeployProfileResponse, ListDeployProfilesRequest, ListDeployProfilesResponse,
    PutDeployProfileRequest, PutDeployProfileResponse,
};
use tddy_service_interface::proto::host::{
    GrantDeployProfileRequest, GrantDeployProfileResponse, ListCrossHostGrantsRequest,
    ListCrossHostGrantsResponse, RevokeCrossHostGrantRequest, RevokeCrossHostGrantResponse,
};
use tddy_service_interface::proto::host::{
    ListSessionDeployProfilesRequest, ListSessionDeployProfilesResponse,
    SetSessionDeployProfilesRequest, SetSessionDeployProfilesResponse,
};
use tddy_task_idle::IdleTimeoutTracker;

use crate::coder_workspaces::{CoderCredentialSource, CoderWorkspaceSource};
use crate::host_key_pins::HostKeyPins;
use crate::host_keypair::HostKeypair;
use crate::host_prompts::HostPromptRegistry;
use crate::host_registry::HostRegistry;
use crate::host_stats::HostStats;
use crate::host_tooling::{HostTooling, HostToolingProbe};
use crate::host_tooling_cache::ToolingCache;
use crate::multi_host::EligibleDaemonSource;
use crate::ssh_agent_add::SshAgentKeyAdder;
use crate::stream::{MpscHostPromptStream, MpscHostStatsStream};

/// The proto coordinate this service answers on, and the one a forwarded call is re-addressed to.
///
/// Named once: a forward that named a different service than the one serving it would reach a
/// method that exists on the peer but is not this one, and the mismatch is invisible until a peer
/// answers the wrong question.
pub(crate) const SERVICE_NAME: &str = "host.HostService";

/// How long a tooling answer is served without probing again. Short enough that an operator who
/// fixes a host's `gh` login sees it on the next visit; long enough that a page load per operator
/// does not re-run `gh auth status` and a TCP connect per desktop protocol each time.
const HOST_TOOLING_CACHE_TTL: Duration = Duration::from_secs(30);

/// Default cadence for refreshing per-core CPU utilization on the host-stats sampling loop.
pub(crate) const HOST_CPU_INTERVAL: Duration = Duration::from_secs(5);

/// Default cadence for refreshing project-dir disk figures on the host-stats sampling loop.
pub(crate) const HOST_DISK_INTERVAL: Duration = Duration::from_secs(60);

/// Everything `host.HostService` answers from.
///
/// `Clone` is shallow and shared: every field is behind an `Arc` or is a value type, so a clone
/// talks to the same registry, prompt feed and agent. The server-streaming handlers need that —
/// they hand the work to a `tokio::spawn`ed producer which must own a `'static` service.
#[derive(Clone)]
pub struct HostServiceImpl {
    config: DaemonConfig,
    user_resolver: SessionUserResolver,
    /// Who holds a token, principal and all: host prompts answer to the operator alone
    /// (`#key-unlock` 3/7). The daemon wires it from the session tokens' verified claims; a
    /// service built without one cannot tell an operator's sign-in from an agent's token, so
    /// [`Self::operator_only`] refuses every caller rather than guess.
    caller_resolver: Option<tddy_daemon_kernel_api::api::SessionCallerResolver>,
    /// Who is reachable **right now**, which is what routing is decided against. Distinct from
    /// `host_registry`, which remembers every host ever seen.
    eligible_daemon_source: Arc<dyn EligibleDaemonSource>,
    /// The common room a forwarded call travels over. `None` is a daemon with no peers, and every
    /// forward refuses with `FailedPrecondition` rather than answering locally.
    common_room_livekit_room: Option<CommonRoom>,
    /// Bumped on every RPC that reaches this service, so relay mode's idle timer sees host traffic.
    idle_tracker: Option<Arc<IdleTimeoutTracker>>,
    /// Durable record of every host seen, behind `ListKnownHosts`.
    host_registry: Arc<dyn HostRegistry>,
    /// Probes what this host has installed and configured, behind `GetHostTooling`.
    host_tooling: Arc<dyn HostToolingProbe>,
    /// The tooling probe's answers, kept for [`HOST_TOOLING_CACHE_TTL`] and shared by concurrent
    /// callers, because every online Hosts-screen row asks on every visit. A probe that panicked is
    /// kept as its message for the same window.
    host_tooling_cache: Arc<ToolingCache<Result<HostTooling, String>>>,
    /// Questions this host is waiting on an operator to answer, behind `StreamHostPrompts` and
    /// `AnswerHostPrompt`. Shared across clones, so the answer arriving on one connection reaches
    /// the prompt raised on another.
    host_prompts: Arc<dyn HostPromptRegistry>,
    /// The grants behind `GrantDeployProfile`, `ListCrossHostGrants` and `RevokeCrossHostGrant`
    /// (`#remote-deploy` 1/8). `None` until the daemon wires one; the three RPCs then refuse.
    deploy_grants: Option<Arc<dyn crate::deploy_grants::DeployGrants>>,
    /// The store behind the deployment-profile RPCs (`#remote-deploy` 2/8). `None` until the
    /// daemon wires one; the four RPCs then refuse.
    deploy_profiles: Option<Arc<dyn tddy_deploy_api::api::ProfileStore>>,
    /// The store behind `List/SetSessionDeployProfiles` (`#remote-deploy` 4/8). `None` until the
    /// daemon wires one; the two RPCs then refuse.
    deploy_assignments: Option<Arc<dyn tddy_deploy_api::api::AssignmentStore>>,
    /// The prompt keys peers published, pinned (`#vault-prompt` 4/5): the store encrypts a peer's
    /// answer only under a key that stands first-sight or matching there.
    host_key_pins: Arc<HostKeyPins>,
    /// The peers' prompts the store has heard, keyed `(peer, prompt_id)` (`#vault-prompt` 4/5).
    /// Written by the follow tasks, read by the store's answer and decline paths.
    peer_prompts: Arc<crate::peer_prompt_follow::PeerPromptCache>,
    /// A peer's changed key the operator released: the follow tasks re-issue that peer's
    /// outstanding prompts under it again, so the dialog learns they may be answered.
    peer_key_releases: tokio::sync::broadcast::Sender<crate::peer_prompt_follow::PeerKeyRelease>,
    /// The keypair a prompt publishes so its answer can be encrypted end to end, and the only thing
    /// on this host able to read one back.
    host_keypair: Arc<dyn HostKeypair>,
    /// What puts an unlocked identity into this host's ssh-agent, behind `AddHostKey`. Injected
    /// because the add is the one step of the flow that touches the operator's real agent —
    /// everything before it (prompt, encryption, decrypt, unlock) runs for real in a test.
    ssh_agent_key_adder: Arc<dyn SshAgentKeyAdder>,
    /// How the private key an operator names is read — as **their** OS user, and only from inside
    /// that user's home. Injected for the same reason the agent is.
    host_user_files: Arc<dyn crate::host_private_key::HostUserFiles>,
    /// Live `StreamHostPrompts` pumps. Exists so a test can observe a **leaked** pump: the prompt
    /// stream is silent by design, so a pump that outlived its subscriber is indistinguishable from
    /// a correctly idle one from the outside.
    prompt_pumps: Arc<AtomicUsize>,
    /// Host machine stats (per-core CPU, memory, load, project-dir disk) for the Host Stats Footer.
    host_stats: Arc<dyn HostStats>,
    /// Reads a Coder account's deployment URL and token from its owner's vault, behind
    /// `ListCoderWorkspaces`. Injected because the vault is `tddy-accounts`'.
    coder_credentials: Arc<dyn CoderCredentialSource>,
    /// Asks a Coder deployment for an account's workspaces. Injected because the HTTP client is
    /// the daemon's.
    coder_workspaces: Arc<dyn CoderWorkspaceSource>,
    /// Extra derived-host sources beyond the SSH-config one the handler builds from this
    /// service's own files, in the order they are asked. Empty until a later kind registers.
    derived_host_sources: Vec<Arc<dyn crate::derived_hosts::DerivedHostSource>>,
    /// Lists a signed-in person's Coder accounts, behind the Coder hosts of `ListDerivedHosts`.
    /// Injected because the vault is `tddy-accounts`'.
    coder_accounts: Arc<dyn crate::coder_derived_hosts::CoderAccountSource>,
    host_cpu_interval: Duration,
    host_disk_interval: Duration,
    /// Resolves a host id to its lifecycle, behind `GetHostLifecycle` / `StartHost` / `StopHost`.
    /// `None` until the daemon wires one: every lifecycle call is then refused, saying so.
    host_lifecycles: Option<Arc<dyn crate::host_lifecycle::HostLifecycleResolver>>,
    /// The registry start/stop tasks are spawned into (the daemon's shared one).
    tasks: Option<std::sync::Arc<dyn tddy_task_api::api::Tasks>>,
    /// The hosts rosters this daemon keeps, behind the roster RPCs.
    host_roster: Arc<dyn crate::host_roster_port::HostRosterPort>,
    /// Measures this host's filesystem, behind `GetHostDisk`. `None` until the daemon wires one:
    /// the call is then refused, saying so.
    filesystem_space:
        Option<Arc<dyn tddy_worktree_service_api::api::filesystem_space::FilesystemSpaceProbe>>,
}

mod peer_forwards;

mod builders;

impl HostServiceImpl {
    /// The operator's login, or a refusal for every credential that is not the operator's own.
    ///
    /// Host prompts answer to the operator alone (`#key-unlock` 3/7): the feed names private-key
    /// paths an operator typed, an answer spends the prompt's one shot at a passphrase, and
    /// `AddHostKey` raises the prompt. All three name the login they act for from the token —
    /// and an agent's token is minted under its operator's login, so the login alone cannot tell
    /// the two apart. The principal can: it is read from the token's signed claims, which a
    /// user's token cannot be rewritten to claim.
    ///
    /// A service built without a caller resolver refuses every caller rather than guess: it
    /// cannot tell an operator's sign-in from an agent's token, and a prompt it answered for the
    /// wrong principal is not recoverable. The daemon's wiring always provides one.
    pub(crate) fn operator_only(&self, token: &str) -> Result<String, Status> {
        let resolve = self.caller_resolver.as_ref().ok_or_else(|| {
            Status::internal("no caller resolver: host prompts answer to the operator alone")
        })?;
        let caller =
            resolve(token).ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        match caller.principal {
            tddy_daemon_kernel_api::api::CallerPrincipal::Operator => Ok(caller.login),
            tddy_daemon_kernel_api::api::CallerPrincipal::Agent
            | tddy_daemon_kernel_api::api::CallerPrincipal::Relay => Err(
                Status::permission_denied("host prompts answer to the operator, not to an agent"),
            ),
        }
    }
}

#[async_trait::async_trait]
impl HostService for HostServiceImpl {
    type StreamHostPromptsStream = MpscHostPromptStream;
    type StreamHostStatsStream = MpscHostStatsStream;
    type WatchHostRosterStream =
        tokio_stream::wrappers::ReceiverStream<Result<HostRosterEvent, Status>>;

    async fn list_eligible_daemons(
        &self,
        request: Request<ListEligibleDaemonsRequest>,
    ) -> Result<Response<ListEligibleDaemonsResponse>, Status> {
        self.list_eligible_daemons_impl(request).await
    }

    /// Every host this daemon has a record of, live or not.
    ///
    /// `ListEligibleDaemons` answers "who can I route to now" and forgets a host the moment it
    /// leaves the room. This answers "what machines does tddy know about", which is what an operator
    /// staring at an unreachable host needs. Liveness is resolved per call, by intersecting the
    /// durable registry with the live roster — never read from disk.
    ///
    /// The join itself belongs to [`crate::host_registry::HostRegistry::known_hosts`], including
    /// the guarantee that the serving daemon always has a row: doing half of it here as well would
    /// leave the invariant provable only against a double that behaves like neither store.
    async fn list_known_hosts(
        &self,
        request: Request<ListKnownHostsRequest>,
    ) -> Result<Response<ListKnownHostsResponse>, Status> {
        self.list_known_hosts_impl(request).await
    }

    /// What a host has installed and configured.
    ///
    /// Addressed by `daemon_instance_id`; the existing peer routing relays it so the probes run on
    /// that host, as that host's OS user. Both facts are per-user — `git config` reads
    /// `$HOME/.gitconfig`, `gh auth status` reads `$HOME/.config/gh/hosts.yml` — so running them as
    /// the daemon's own user would answer for the wrong account.
    ///
    /// Routed **before** the caller is authenticated, like the roster RPCs and
    /// [`Self::resolve_work_item_base`]: the token is verified by the daemon that serves the call, and
    /// a peer's user mapping is not this one's to judge. Authenticating first would refuse an
    /// operator whose GitHub user maps to an OS user on the host being probed but not on whichever
    /// host their browser happens to be talking to.
    async fn get_host_tooling(
        &self,
        request: Request<GetHostToolingRequest>,
    ) -> Result<Response<GetHostToolingResponse>, Status> {
        self.get_host_tooling_impl(request).await
    }

    /// Questions this host is waiting on an operator to answer.
    ///
    /// ⚠ The stream is silent almost all the time, so the sampling task **must** select on
    /// `tx.closed()` as well as breaking on a send error — see [`MpscHostPromptStream`]. The
    /// regression test for it is `packages/tddy-daemon/tests/stream_host_prompts_rpc.rs`.
    async fn stream_host_prompts(
        &self,
        request: Request<StreamHostPromptsRequest>,
    ) -> Result<Response<Self::StreamHostPromptsStream>, Status> {
        self.stream_host_prompts_impl(request).await
    }

    /// Submit the encrypted answer to a pending prompt.
    ///
    /// The request carries ciphertext only; the plaintext exists in this process for the duration of
    /// the unlock and is never persisted or logged.
    async fn answer_host_prompt(
        &self,
        request: Request<AnswerHostPromptRequest>,
    ) -> Result<Response<AnswerHostPromptResponse>, Status> {
        self.answer_host_prompt_impl(request).await
    }

    /// Load a private key into this host's ssh-agent.
    ///
    /// This is the call that raises a passphrase prompt: it issues one, waits for the answer to
    /// arrive on `AnswerHostPrompt`, decrypts it with this host's private key, unlocks the key at
    /// `subject`, hands the identity to the agent and drops the plaintext. It returns only once the
    /// add has succeeded or failed, so the browser learns the outcome from the call it started.
    ///
    /// Nothing about the answer — decrypted or not — is logged here at any level.
    async fn add_host_key(
        &self,
        request: Request<AddHostKeyRequest>,
    ) -> Result<Response<AddHostKeyResponse>, Status> {
        self.add_host_key_impl(request).await
    }

    /// The private keys this host's operator could load into their agent.
    ///
    /// What makes the key field on the Hosts row a picker instead of a typed path. Every path it
    /// offers is a path [`add_host_key`](Self::add_host_key) will accept: the same OS user, the
    /// same home, the same confinement — a listing whose choices the add then refused would be
    /// worse than no listing.
    ///
    /// Routed like the add for the same reason: the keys are files on one machine.
    ///
    /// Says nothing about what is on disk beyond the keys themselves — see
    /// [`crate::host_private_key::list_key_candidates`] for why an absent `~/.ssh`, an unreadable
    /// one and an empty one are one answer.
    async fn list_host_key_candidates(
        &self,
        request: Request<ListHostKeyCandidatesRequest>,
    ) -> Result<Response<ListHostKeyCandidatesResponse>, Status> {
        self.list_host_key_candidates_impl(request).await
    }

    /// Explicit OpenSSH `Host` aliases in this OS user's `~/.ssh/config`.
    ///
    /// Routed like [`Self::list_host_key_candidates`]: the file is on one machine. Honesty is the
    /// opposite of that listing: unreadable is FAILED, not empty.
    async fn list_ssh_config_hosts(
        &self,
        request: Request<ListSshConfigHostsRequest>,
    ) -> Result<Response<ListSshConfigHostsResponse>, Status> {
        self.list_ssh_config_hosts_impl(request).await
    }

    /// The workspaces one Coder account can reach, with their status.
    ///
    /// Routed like [`Self::list_ssh_config_hosts`], and honest the same way: an account with no
    /// workspaces is OK and empty; a locked vault, a rejected token and an unreachable deployment
    /// are each FAILED with a reason of their own.
    async fn list_coder_workspaces(
        &self,
        request: Request<ListCoderWorkspacesRequest>,
    ) -> Result<Response<ListCoderWorkspacesResponse>, Status> {
        self.list_coder_workspaces_impl(request).await
    }

    /// The hosts this daemon reaches through a remote shell: its OS user's SSH config aliases.
    ///
    /// Routed like [`Self::list_ssh_config_hosts`], and honest the same way: a daemon that reaches
    /// none is OK and empty; an SSH config that cannot be read is FAILED with its reason.
    async fn list_derived_hosts(
        &self,
        request: Request<ListDerivedHostsRequest>,
    ) -> Result<Response<ListDerivedHostsResponse>, Status> {
        self.list_derived_hosts_impl(request).await
    }

    /// Stream host telemetry for the selected daemon. Authenticates `session_token`, then spawns a
    /// sampling task that emits one `HostStatsEvent` immediately (both CPU and disk), then refreshes
    /// CPU and disk on two independent cadences, pushing an event carrying the latest CPU and disk
    /// snapshot on each tick. The task ends when the receiver is dropped (client unsubscribe).
    async fn stream_host_stats(
        &self,
        request: Request<StreamHostStatsRequest>,
    ) -> Result<Response<Self::StreamHostStatsStream>, Status> {
        self.stream_host_stats_impl(request).await
    }

    async fn get_host_lifecycle(
        &self,
        request: Request<GetHostLifecycleRequest>,
    ) -> Result<Response<GetHostLifecycleResponse>, Status> {
        self.get_host_lifecycle_impl(request).await
    }

    async fn start_host(
        &self,
        request: Request<HostLifecycleOpRequest>,
    ) -> Result<Response<HostLifecycleOpResponse>, Status> {
        self.start_host_impl(request).await
    }

    async fn stop_host(
        &self,
        request: Request<HostLifecycleOpRequest>,
    ) -> Result<Response<HostLifecycleOpResponse>, Status> {
        self.stop_host_impl(request).await
    }

    async fn set_host_shutdown(
        &self,
        request: Request<SetHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        self.set_host_shutdown_impl(request).await
    }

    async fn extend_host_shutdown(
        &self,
        request: Request<ExtendHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        self.extend_host_shutdown_impl(request).await
    }

    async fn cancel_host_shutdown(
        &self,
        request: Request<CancelHostShutdownRequest>,
    ) -> Result<Response<HostShutdownResponse>, Status> {
        self.cancel_host_shutdown_impl(request).await
    }

    async fn list_host_roster(
        &self,
        request: Request<ListHostRosterRequest>,
    ) -> Result<Response<ListHostRosterResponse>, Status> {
        self.list_host_roster_impl(request).await
    }

    async fn watch_host_roster(
        &self,
        request: Request<WatchHostRosterRequest>,
    ) -> Result<Response<Self::WatchHostRosterStream>, Status> {
        self.watch_host_roster_impl(request).await
    }

    async fn add_roster_host(
        &self,
        request: Request<AddRosterHostRequest>,
    ) -> Result<Response<AddRosterHostResponse>, Status> {
        self.add_roster_host_impl(request).await
    }

    async fn remove_roster_host(
        &self,
        request: Request<RemoveRosterHostRequest>,
    ) -> Result<Response<RemoveRosterHostResponse>, Status> {
        self.remove_roster_host_impl(request).await
    }

    async fn put_host_launch_script(
        &self,
        request: Request<PutHostLaunchScriptRequest>,
    ) -> Result<Response<PutHostLaunchScriptResponse>, Status> {
        self.put_host_launch_script_impl(request).await
    }

    async fn get_host_launch_scripts(
        &self,
        request: Request<GetHostLaunchScriptsRequest>,
    ) -> Result<Response<GetHostLaunchScriptsResponse>, Status> {
        self.get_host_launch_scripts_impl(request).await
    }

    async fn get_host_launch_script_example(
        &self,
        request: Request<GetHostLaunchScriptExampleRequest>,
    ) -> Result<Response<GetHostLaunchScriptExampleResponse>, Status> {
        self.get_host_launch_script_example_impl(request).await
    }

    async fn install_host_launch_scripts(
        &self,
        request: Request<InstallHostLaunchScriptsRequest>,
    ) -> Result<Response<InstallHostLaunchScriptsResponse>, Status> {
        self.install_host_launch_scripts_impl(request).await
    }

    async fn probe_host_launch_scripts(
        &self,
        request: Request<ProbeHostLaunchScriptsRequest>,
    ) -> Result<Response<ProbeHostLaunchScriptsResponse>, Status> {
        self.probe_host_launch_scripts_impl(request).await
    }

    async fn put_host_worktree_launch_script(
        &self,
        request: Request<PutHostWorktreeLaunchScriptRequest>,
    ) -> Result<Response<PutHostWorktreeLaunchScriptResponse>, Status> {
        self.put_host_worktree_launch_script_impl(request).await
    }

    async fn get_host_worktree_launch_scripts(
        &self,
        request: Request<GetHostWorktreeLaunchScriptsRequest>,
    ) -> Result<Response<GetHostWorktreeLaunchScriptsResponse>, Status> {
        self.get_host_worktree_launch_scripts_impl(request).await
    }

    async fn get_host_disk(
        &self,
        request: Request<GetHostDiskRequest>,
    ) -> Result<Response<GetHostDiskResponse>, Status> {
        self.get_host_disk_impl(request).await
    }

    /// Grant a session the use of one of this host's deployment profiles (`#remote-deploy` 1/8).
    async fn grant_deploy_profile(
        &self,
        request: Request<GrantDeployProfileRequest>,
    ) -> Result<Response<GrantDeployProfileResponse>, Status> {
        self.grant_deploy_profile_impl(request).await
    }

    /// The deploy-profile grants this host holds (`#remote-deploy` 1/8).
    async fn list_cross_host_grants(
        &self,
        request: Request<ListCrossHostGrantsRequest>,
    ) -> Result<Response<ListCrossHostGrantsResponse>, Status> {
        self.list_cross_host_grants_impl(request).await
    }

    /// Revoke one deploy-profile grant (`#remote-deploy` 1/8).
    async fn revoke_cross_host_grant(
        &self,
        request: Request<RevokeCrossHostGrantRequest>,
    ) -> Result<Response<RevokeCrossHostGrantResponse>, Status> {
        self.revoke_cross_host_grant_impl(request).await
    }

    /// The deployment profiles this daemon owns (`#remote-deploy` 2/8).
    async fn list_deploy_profiles(
        &self,
        request: Request<ListDeployProfilesRequest>,
    ) -> Result<Response<ListDeployProfilesResponse>, Status> {
        self.list_deploy_profiles_impl(request).await
    }

    /// One deployment profile (`#remote-deploy` 2/8).
    async fn get_deploy_profile(
        &self,
        request: Request<GetDeployProfileRequest>,
    ) -> Result<Response<GetDeployProfileResponse>, Status> {
        self.get_deploy_profile_impl(request).await
    }

    /// Validate and write a deployment profile (`#remote-deploy` 2/8).
    async fn put_deploy_profile(
        &self,
        request: Request<PutDeployProfileRequest>,
    ) -> Result<Response<PutDeployProfileResponse>, Status> {
        self.put_deploy_profile_impl(request).await
    }

    /// Delete a deployment profile (`#remote-deploy` 2/8).
    async fn delete_deploy_profile(
        &self,
        request: Request<DeleteDeployProfileRequest>,
    ) -> Result<Response<DeleteDeployProfileResponse>, Status> {
        self.delete_deploy_profile_impl(request).await
    }

    /// The deployment profiles a session on this host may use (`#remote-deploy` 4/8).
    async fn list_session_deploy_profiles(
        &self,
        request: Request<ListSessionDeployProfilesRequest>,
    ) -> Result<Response<ListSessionDeployProfilesResponse>, Status> {
        self.list_session_deploy_profiles_impl(request).await
    }

    /// Replace the deployment profiles a session on this host may use (`#remote-deploy` 4/8).
    async fn set_session_deploy_profiles(
        &self,
        request: Request<SetSessionDeployProfilesRequest>,
    ) -> Result<Response<SetSessionDeployProfilesResponse>, Status> {
        self.set_session_deploy_profiles_impl(request).await
    }
}

mod stats_stream;

mod listings;

mod prompts;

mod host_keys;

mod coder_workspaces;

mod derived_hosts;

mod coder_derived_hosts;
mod derived_host_resolution;

mod host_lifecycle;

mod host_roster;

mod host_shutdown;

mod deploy_grants;

mod deploy_profiles;

mod session_deploy_profiles;
pub use derived_host_resolution::{DerivedHostResolutionError, ResolvedDerivedHost};
