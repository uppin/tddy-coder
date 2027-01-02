//! The daemon's configuration — users, tools, LiveKit, GitHub, etc. — as a library of values
//! their readers name: [`DaemonConfig`] and every section under it, loaded through the filesystem
//! port with the mapping file this deployment reads handed in as an argument.
//!
//! What a daemon does with the process environment (the `TDDY_*` override layers, the socket
//! path's `XDG_RUNTIME_DIR` fallback) and with the crates that consume these values (the sandbox's
//! cgroups, the discovery warm-up) stays beside those consumers, in the kernel — this crate names
//! no deep type. [`toolchain`] holds the toolchain value and its rule; the process reads that feed
//! the rule are `tddy-spawn`'s.

#[cfg(test)]
use std::path::Path;
use std::path::PathBuf;
#[cfg(test)]
use std::time::Duration;

use tddy_log_config::LogConfig;

pub use crate::live_users::LiveUsers;

fn default_spawn_mouse() -> bool {
    true
}

fn default_spawn_worker_request_timeout_secs() -> u64 {
    300
}

fn default_session_start_timeout_secs() -> u64 {
    600
}

/// Thirty seconds, the deadline `peer_forwarding::PEER_FORWARD_TIMEOUT` is built from: one
/// definition, so the config default and the kernel's constant cannot drift apart.
pub const fn default_peer_forward_timeout_secs() -> u64 {
    30
}

fn default_common_room_set_metadata_timeout_secs() -> u64 {
    60
}

/// An optional string whose empty or whitespace-only value means "not set".
fn blank_as_none<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value: Option<String> = serde::Deserialize::deserialize(deserializer)?;
    Ok(value.filter(|s| !s.trim().is_empty()))
}

/// How long a freshly spawned session process is watched for an immediate exit before it is
/// reported as started. Long enough to catch a binary that dies on its own arguments, short
/// enough not to stall the caller.
pub fn default_spawn_startup_grace_period_ms() -> u64 {
    500
}

/// How often that watch checks. Fine-grained so a healthy spawn returns promptly.
pub fn default_spawn_startup_poll_interval_ms() -> u64 {
    25
}

/// How long an agent on a session's target may take to be started there: long enough for a
/// transport that reaches its target anew for every terminal — a Coder workspace's runs its
/// command ~10 s after it is spawned — to connect and run it.
pub fn default_remote_agent_start_timeout_secs() -> u64 {
    60
}

pub use crate::timings::DEFAULT_SESSION_ROOM_GIT_TIMEOUT;

fn default_codex_oauth_loopback_proxy_eligible() -> bool {
    true
}

pub use crate::sections::{
    AppDebugToolsConfig, IndexDaemonConfig, ProjectHomeConfig, RelayConfig,
    CANONICAL_TDDY_CODER_REMOTES,
};

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct DaemonConfig {
    #[serde(default)]
    pub listen: ListenConfig,
    /// The private Prometheus listener; `None` binds nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metrics: Option<MetricsConfig>,
    /// `metrics_store:` — the daily SQLite resource history under `<tddy data dir>/metrics/`.
    /// Independent of `metrics:`: on by default, listener or not.
    #[serde(default, skip_serializing_if = "MetricsStoreConfig::is_default")]
    pub metrics_store: MetricsStoreConfig,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_bundle_path: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub livekit: Option<LiveKitConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<GitHubConfig>,
    /// Directory holding server-side auth state: this daemon's Ed25519 session-token signing key
    /// (`signing_key.pem`, mode `0600`, generated on first boot) and each user's credential vault
    /// (`credentials-<hex login>.vault`, mode `0600`), sealing the GitHub access token their login
    /// granted — the credential PR-status reads act with. Unset means no GitHub token is retained, so PR status reports itself
    /// *unavailable* for a real login — and the signing key lives in the `auth` directory under
    /// `tddy_data_dir` instead. Session tokens themselves are stateless and are never stored here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth_storage: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<LogConfig>,
    /// Path to a `tddy-coder` config file (e.g. `dev.config.yaml`) whose `log:` block is passed
    /// verbatim to spawned children as their `--config`, so operators own child log routing (e.g.
    /// routing `libwebrtc*` / `livekit*` chatter to a separate file at INFO). Relative to the
    /// daemon's cwd. When unset, the spawner synthesizes a minimal log config from the daemon `log:`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coder_config_path: Option<PathBuf>,
    /// The GitHub-login → OS-user map every token-gated RPC authorizes by. A shared holder rather
    /// than a `Vec`: cloning this config shares these rows, so a row enrolled at run time is seen
    /// by every service built from it — see [`LiveUsers`].
    #[serde(default, skip_serializing)]
    pub users: LiveUsers,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_tools: Vec<AllowedTool>,
    /// Directory holding this deployment's tddy binaries (`tddy-tools`, `tddy-sandbox-runner`,
    /// `tddy-index-daemon`, …). Absent — the ordinary case — means "beside the running daemon",
    /// which is how `./install` ships them and where a dev `target/debug` tree has them.
    ///
    /// Stated as its own key because the answer used to be *derived* from `allowed_tools[0].path`,
    /// a UI menu entry naming which `tddy-coder` build to offer an operator. That made the
    /// toolchain's location a side effect of a dropdown, and — since those paths are relative in
    /// every dev config — produced commands that resolved against each consumer's own cwd.
    /// `tddy_spawn::toolchain::toolchain(config)` resolves it into a [`toolchain::TddyToolchain`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toolchain_dir: Option<String>,
    /// Allowed coding backends / agents (`tddy-coder --agent` values), with optional UI labels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_agents: Vec<AllowedAgent>,
    /// Relative to each OS user's home directory (e.g. `repos` → `~/repos/`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repos_base_path: Option<String>,
    /// When true (default), spawned `tddy-*` processes receive `--mouse` (browser / touch terminals).
    #[serde(default = "default_spawn_mouse")]
    pub spawn_mouse: bool,
    /// Max seconds for clone/spawn work (`SpawnClient` round-trip or direct `spawn_as_user` /
    /// `clone_as_user`). Minimum effective value is 1.
    #[serde(default = "default_spawn_worker_request_timeout_secs")]
    pub spawn_worker_request_timeout_secs: u64,
    /// Max seconds a whole session start may take — provisioning, the worktree cut, the agent
    /// launch — before it is cancelled, cleaned up and failed with `DeadlineExceeded` naming the
    /// step it was on. Minimum effective value is 1.
    #[serde(default = "default_session_start_timeout_secs")]
    pub session_start_timeout_secs: u64,
    /// Max seconds a forwarded unary RPC to a peer daemon, or the opening of a forwarded server
    /// stream, may wait for the peer to answer before failing with `DeadlineExceeded`. Minimum
    /// effective value is 1. The per-frame idle timeout of a forwarded stream is not configurable.
    #[serde(default = "default_peer_forward_timeout_secs")]
    pub peer_forward_timeout_secs: u64,
    /// How long a freshly spawned session process is watched for an immediate exit before the
    /// spawn is reported as successful. Minimum effective value is 1ms.
    #[serde(default = "default_spawn_startup_grace_period_ms")]
    pub spawn_startup_grace_period_ms: u64,
    /// How often that watch polls. Minimum effective value is 1ms.
    #[serde(default = "default_spawn_startup_poll_interval_ms")]
    pub spawn_startup_poll_interval_ms: u64,
    /// Max seconds an agent on a session's target may take to be started there — from the spawn
    /// of its terminal (the transport's client) until it records its pid on the target — before
    /// the start fails. Covers the transport's connect time. Minimum effective value is 1.
    #[serde(default = "default_remote_agent_start_timeout_secs")]
    pub remote_agent_start_timeout_secs: u64,
    /// Timing budget for the specialized-subagent warm-up gate (see [`AgentWarmupConfig`]).
    #[serde(default)]
    pub agent_warmup: AgentWarmupConfig,
    /// Cadence and patience of the session-room poll loop (see [`SessionRoomConfig`]).
    #[serde(default)]
    pub session_room: SessionRoomConfig,
    /// Stable id for this daemon in a shared LiveKit room (multi-host). When set, spawned tools
    /// and ConnectSession use `daemon-{instance_id}-{session_id}` as LiveKit server identity.
    /// Overridable at startup via the `TDDY_DAEMON_INSTANCE_ID` env var (see `apply_env_overrides`
    /// in `runtime.rs`); falls back to the machine short hostname when neither is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daemon_instance_id: Option<String>,
    /// When true, append `-<unix_ms>` once per process to the resolved instance id (YAML override
    /// or hostname default) so multiple local daemons avoid LiveKit `DuplicateIdentity` in
    /// `common_room`. Intended for desktop dev / overlapping CLI embed + standalone runs.
    #[serde(default)]
    pub daemon_instance_id_append_startup_timestamp: bool,
    /// When true (default), this daemon may bind the Codex OAuth loopback TCP port (e.g. 127.0.0.1:1455)
    /// and relay browser callbacks to session hosts via LiveKit. Set false when another process
    /// already uses that port or this instance must not act as the operator-side OAuth proxy.
    #[serde(default = "default_codex_oauth_loopback_proxy_eligible")]
    pub codex_oauth_loopback_proxy_eligible: bool,
    /// Optional Telegram bot notifications (see `telegram_notifier` module).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub telegram: Option<TelegramConfig>,
    /// When set, this daemon runs in relay mode: no web bundle, idle-timeout auto-shutdown,
    /// forwards RPCs to a remote peer via LiveKit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<RelayConfig>,
    /// Override the tddy home data directory. When absent, the profile default is used
    /// (`tmp/.tddy` in debug builds, `$HOME/.tddy` in release builds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tddy_data_dir: Option<PathBuf>,
    /// Screen-sharing bridge binary configuration (VNC + RDP paths).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_sharing: Option<ScreenSharingConfig>,
    /// Git behavior for daemon-side remote operations (see `GitConfig`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git: Option<GitConfig>,
    /// Credential propagation between daemons (see [`KeyringConfig`]). Absent = this daemon
    /// propagates credentials to no peer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyring: Option<KeyringConfig>,
    /// Linux rootless cgroups sandbox delegation (see `SandboxCgroupConfig`). None = runtime defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox_cgroup: Option<SandboxCgroupConfig>,
    /// Local Unix-domain socket transport (see `LocalConfig`). Absent = defaults (socket path
    /// resolved at bind time).
    #[serde(default)]
    pub local: LocalConfig,
    /// The warm code-intelligence index daemon this daemon starts, supervises and stops (see
    /// [`IndexDaemonConfig`]). Absent = [`IndexDaemonConfig::default`]; the section only overrides.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index_daemon: Option<IndexDaemonConfig>,
    /// Project-home sessions (`#project-home` 6/7, see [`ProjectHomeConfig`]). Absent =
    /// [`ProjectHomeConfig::default`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_home: Option<ProjectHomeConfig>,
    /// `ssh_keys:` — how a key tddy loads into an ssh-agent is kept there (`#key-unlock` 1/7, see
    /// [`SshKeysConfig`]). Absent = every setting unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_keys: Option<SshKeysConfig>,

    /// Browser DEBUG mask exposed to tddy-web via `GET /api/config` (`debug` field). A `debug`-package
    /// namespace mask (e.g. `tddy:term:*`, or `tddy:term:write,tddy:term:resize`) that enables scoped
    /// `[tddy]` diagnostics in the browser. Mainly for `./web-dev` to debug terminal garbling /
    /// misalignment. The browser invalidates any local override when this value changes. None = off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debug: Option<String>,

    /// `app_debug_tools:` — the master switch of the app debug tools and the git URLs that make a
    /// project a tddy-coder project (`#app-debug`, see [`AppDebugToolsConfig`]). Absent =
    /// [`AppDebugToolsConfig::default`]: off, with the canonical remotes as the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_debug_tools: Option<AppDebugToolsConfig>,

    /// Largest single session attachment this host will serve or materialize, in bytes. Bounds
    /// `StreamReadHostDocument` and is advertised to clients so a picker can refuse an oversized
    /// document before uploading it. A host setting rather than a constant: hosts differ in disk
    /// and link capacity, and a browser cannot guess. Note this is a *policy* cap — the unary
    /// `ReadHostDocument` keeps its own, smaller `MAX_HOST_DOCUMENT_BYTES` ceiling, which is a
    /// transport message-size limit.
    #[serde(default = "default_max_attachment_bytes")]
    pub max_attachment_bytes: u64,

    /// `session_stop:` — the SIGTERM grace every per-session stop gives its agent before the
    /// SIGKILL (`#hard-stop` 1/5). Absent = [`SessionStopConfig::default`]: 30 s.
    #[serde(default)]
    pub session_stop: SessionStopConfig,

    /// `freeze_watchdog:` — when a running session gone quiet is captured and the operator told
    /// (`#hard-stop` 4/5). Absent = [`FreezeWatchdogConfig::default`]: on, 50 minutes.
    #[serde(default)]
    pub freeze_watchdog: FreezeWatchdogConfig,

    /// `deploy:` — the deployment target kinds this host offers (`#remote-deploy` 2/9, see
    /// [`DeployConfig`]). Absent = none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deploy: Option<DeployConfig>,
}

/// 64 MiB — comfortably above a screenshot, a PDF spec or a log excerpt, well below anything that
/// would strain a host's disk or a LiveKit data channel.
fn default_max_attachment_bytes() -> u64 {
    64 * 1024 * 1024
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            listen: ListenConfig::default(),
            metrics: None,
            metrics_store: MetricsStoreConfig::default(),
            web_bundle_path: None,
            toolchain_dir: None,
            livekit: None,
            github: None,
            auth_storage: None,
            log: None,
            coder_config_path: None,
            users: LiveUsers::default(),
            allowed_tools: Vec::new(),
            allowed_agents: Vec::new(),
            repos_base_path: None,
            spawn_mouse: true,
            spawn_worker_request_timeout_secs: default_spawn_worker_request_timeout_secs(),
            session_start_timeout_secs: default_session_start_timeout_secs(),
            peer_forward_timeout_secs: default_peer_forward_timeout_secs(),
            spawn_startup_grace_period_ms: default_spawn_startup_grace_period_ms(),
            spawn_startup_poll_interval_ms: default_spawn_startup_poll_interval_ms(),
            remote_agent_start_timeout_secs: default_remote_agent_start_timeout_secs(),
            agent_warmup: AgentWarmupConfig::default(),
            session_room: SessionRoomConfig::default(),
            daemon_instance_id: None,
            daemon_instance_id_append_startup_timestamp: false,
            codex_oauth_loopback_proxy_eligible: default_codex_oauth_loopback_proxy_eligible(),
            telegram: None,
            relay: None,
            tddy_data_dir: None,
            screen_sharing: None,
            git: None,
            keyring: None,
            sandbox_cgroup: None,
            local: LocalConfig::default(),
            index_daemon: None,
            project_home: None,
            ssh_keys: None,
            debug: None,
            app_debug_tools: None,
            max_attachment_bytes: default_max_attachment_bytes(),
            session_stop: SessionStopConfig::default(),
            freeze_watchdog: FreezeWatchdogConfig::default(),
            deploy: None,
        }
    }
}

impl DaemonConfig {
    /// One line per retired key this config still carries, for the daemon to log once at
    /// startup. A retired key loads and is ignored: `project_home.idle_stop_secs` — main is no
    /// longer stopped for idleness; stopping an idle session is an automation
    /// (`#automations` 1/4).
    pub fn retired_key_warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        if self
            .project_home
            .as_ref()
            .is_some_and(|section| section.idle_stop_secs.is_some())
        {
            warnings.push(
                "config key project_home.idle_stop_secs is retired and ignored: main is no longer \
                 stopped for idleness; stop an idle session with an automation instead"
                    .to_string(),
            );
        }
        warnings
    }
}

/// Telegram Bot API integration (teloxide). Loaded from daemon YAML under `telegram:`.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TelegramConfig {
    #[serde(default)]
    pub enabled: bool,
    pub bot_token: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chat_ids: Vec<i64>,
}

pub use crate::freeze_watchdog::{
    FreezeWatchdogConfig, DEFAULT_QUIET_MINUTES, FREEZE_WATCHDOG_TICK,
};
pub use crate::session_stop::{
    SessionStopConfig, DEFAULT_CAPTURE_BUDGET_SECS, DEFAULT_STOP_GRACE_SECS, STOP_ANSWER_SLACK,
};

pub use crate::screen_sharing::{
    resolve_ios_simulator_binary_path, resolve_rdp_binary_path, resolve_vnc_binary_path,
    resolve_x11vnc_binary_path, ScreenSharingConfig,
};

mod remote_git_repo;
pub use remote_git_repo::resolve_remote_git_repo_path;

pub mod access;
pub mod agent_cli;
pub mod daemon_hook_urls;
mod daemon_methods;
pub mod deploy;
pub mod env_overrides;
pub mod first_login_enrolment;
pub mod freeze_watchdog;
pub mod live_users;
pub mod livekit_creds;
pub mod removed_agent_keys;
pub mod sandbox_paths;
pub mod screen_sharing;
pub mod sections;
pub mod session_stop;
pub mod ssh_keys;
pub mod timings;
pub mod toolchain;
pub mod users_file;
#[cfg(test)]
use agent_cli::find_real_harness_in;
pub use agent_cli::{find_real_harness_on_host, is_wrapper_shim_dir, resolve_harness_binary_name};

pub use removed_agent_keys::{refuse_removed_agent_keys, RemovedAgentConfigError, RemovedAgentKey};

use crate::access::AllowedTool;
pub use crate::deploy::{DeployConfig, DeployTargetKind};
#[cfg(test)]
use crate::sandbox_paths::resolve_sandbox_config_path_with;
pub use crate::sandbox_paths::{
    resolve_sandbox_config_path, sandbox_config_os_token, SANDBOX_CONFIG_BASENAME,
    SANDBOX_CONFIG_ENV,
};
use crate::sections::GitConfig;
use crate::sections::KeyringConfig;
use crate::sections::LocalConfig;
use crate::sections::SandboxCgroupConfig;
pub use crate::ssh_keys::SshKeysConfig;
use crate::timings::AgentWarmupConfig;
use crate::timings::SessionRoomConfig;

/// `metrics:` — the private Prometheus listener. Absent: no metrics listener is bound at all.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct MetricsConfig {
    /// Where `GET /metrics` is served, e.g. `127.0.0.1:9464`. Never the web listener.
    pub listen: std::net::SocketAddr,
}

/// `metrics_store:` — how the daemon records its resource history (`tddy-metrics-store`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct MetricsStoreConfig {
    /// Record at all. Default `true`.
    #[serde(default = "default_metrics_store_enabled")]
    pub enabled: bool,
    /// Seconds between samples. Default 60; at least 10.
    #[serde(default = "default_metrics_store_sample_interval_secs")]
    pub sample_interval_secs: u64,
    /// Days of day files kept. Default 7; at least 1.
    #[serde(default = "default_metrics_store_retention_days")]
    pub retention_days: u32,
    /// Record every live session's process tree (`session_*` series). Default `true`; `false`
    /// walks no tree and asks the session host for nothing.
    #[serde(default = "default_metrics_store_session_processes")]
    pub session_processes: bool,
}

fn default_metrics_store_enabled() -> bool {
    true
}

fn default_metrics_store_sample_interval_secs() -> u64 {
    60
}

fn default_metrics_store_retention_days() -> u32 {
    7
}

fn default_metrics_store_session_processes() -> bool {
    true
}

impl Default for MetricsStoreConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sample_interval_secs: 60,
            retention_days: 7,
            session_processes: true,
        }
    }
}

impl MetricsStoreConfig {
    /// The defaults, so a file that leaves the section out writes nothing back.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Refuse a section that asks for a sample interval below 10 s or a retention below a day,
    /// naming the field and the floor.
    pub fn validate(&self) -> anyhow::Result<()> {
        if self.sample_interval_secs < 10 {
            anyhow::bail!(
                "metrics_store.sample_interval_secs must be at least 10, got {}",
                self.sample_interval_secs
            );
        }
        if self.retention_days == 0 {
            anyhow::bail!("metrics_store.retention_days must be at least 1, got 0");
        }
        Ok(())
    }
}

/// Refuse a `metrics.listen` that would put `/metrics` on the public web port.
///
/// Returns the error naming both settings when `metrics.listen`'s port equals `listen.web_port`.
/// No `metrics:` section, or no `web_port` to clash with, is accepted: the former binds nothing,
/// and the latter is [`DaemonConfig`]'s own startup error, not this check's.
pub fn check_metrics_listen(
    listen: &ListenConfig,
    metrics: Option<&MetricsConfig>,
) -> Result<(), String> {
    let (Some(metrics), Some(web_port)) = (metrics, listen.web_port) else {
        return Ok(());
    };
    if metrics.listen.port() == web_port {
        return Err(format!(
            "metrics.listen ({}) must not share its port with listen.web_port ({web_port}): \
             /metrics is served on a private listener of its own, never on the public web port",
            metrics.listen,
        ));
    }
    Ok(())
}

#[derive(Debug, Default, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ListenConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_host: Option<String>,
    /// Externally-reachable HTTP base URL peer daemons use to reach this daemon's Connect-HTTP
    /// surface (today: `auth.LiveKitTokenService/MintLiveKitToken`, used by `tddy-remote-git-repo`
    /// to mint the common-room LiveKit token before driving `remote_git.RemoteGitService/Serve`).
    ///
    /// When unset, falls back to `http://127.0.0.1:{web_port}` — correct for single-host deployments
    /// and tests where every daemon is in-process on loopback, but unreachable from a peer on
    /// another host. Operators with peers on other hosts set this to the daemon's external URL
    /// (e.g. `http://ws-01.internal:9000`). The facilitating daemon publishes this in
    /// `AgentClonePlacement.facilitating_daemon_url` so an owning daemon that has never seen the
    /// project can clone it (PRD AC37).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advertise_url: Option<String>,
}

/// How the ICE agent gathers host candidates on tddy's LiveKit connections.
///
/// The default is [`IceGathering::GatherOnce`] because the SDK's `GatherContinually`
/// re-gathers on every network change and leaks the superseded host-candidate sockets
/// (livekit/rust-sdks#1512), which exhausted a multi-homed daemon's file descriptor limit.
/// An operator who needs established sessions to survive a network switch without a
/// reconnect cycle opts into [`IceGathering::GatherContinually`] knowingly.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IceGathering {
    #[default]
    GatherOnce,
    GatherContinually,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct LiveKitConfig {
    /// Whether this daemon joins its common room at all.
    ///
    /// Defaults to **`false`**, so the common room is opt-in: a block carrying url, key, secret and
    /// room names a room the operator *could* join, not one this daemon does. Turning it off is
    /// therefore a one-key edit rather than the deletion of a working block — every other field
    /// survives, and turning it back on restores exactly what was there.
    ///
    /// It governs the **common room only**. Session tokens are signed with the daemon's own key and
    /// not with anything in this block, so a disabled daemon — or one with no `livekit:` block at
    /// all — still authenticates its own gated RPCs, including the one an operator re-enables it
    /// from. Per-session rooms, screen sharing and the rooms panel read the same block for their
    /// own purposes and are not governed by it.
    #[serde(default)]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_secret: Option<String>,
    /// URL handed to clients and session terminal bridges in place of `url`. A blank value reads
    /// as absent: the Settings form saves an empty field as `''`, and kept as `Some("")` it would
    /// shadow `url` for every reader that prefers the public URL.
    #[serde(
        default,
        deserialize_with = "blank_as_none",
        skip_serializing_if = "Option::is_none"
    )]
    pub public_url: Option<String>,
    /// Shared LiveKit room for presence (browser + tddy-* tools). Exposed to web as `common_room` in `/api/config`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub common_room: Option<String>,
    /// Total wall-clock time the daemon spends retrying `set_metadata` for the common-room advertisement
    /// in one publish round. The LiveKit Rust SDK uses a fixed **5 s** timeout **per attempt**; this value
    /// caps how long we keep trying before treating the round as failed (minimum effective **1** second).
    #[serde(default = "default_common_room_set_metadata_timeout_secs")]
    pub common_room_set_metadata_timeout_secs: u64,
    /// How the ICE agent gathers host candidates on this daemon's LiveKit connections.
    /// See [`IceGathering`] for why the default is what it is.
    #[serde(default)]
    pub ice_gathering: IceGathering,
}

impl Default for LiveKitConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            url: None,
            api_key: None,
            api_secret: None,
            public_url: None,
            common_room: None,
            common_room_set_metadata_timeout_secs: default_common_room_set_metadata_timeout_secs(),
            ice_gathering: IceGathering::default(),
        }
    }
}

impl LiveKitConfig {
    /// Whether `livekit` names a common room this daemon may join.
    ///
    /// The **one** predicate every join path asks, so "is the common room on?" is decided in a
    /// single place rather than re-derived per call site. It answers only the operator's switch —
    /// whether the block is *complete* enough to join is [`CommonRoomTarget::from_livekit`]'s
    /// question, and the two are deliberately separate: a disabled daemon and a misconfigured one
    /// are different operator problems and must be reported differently.
    pub fn common_room_enabled(livekit: Option<&Self>) -> bool {
        livekit.is_some_and(|livekit| livekit.enabled)
    }
}

pub use crate::access::{AllowedAgent, GitHubConfig, UserMapping};

/// The single source of truth for "what tool should a session run when nothing more specific was
/// requested" — used by `StartSession`/`ResumeSession`/Telegram workflow spawn alike, so they
/// can never independently drift on the default (see `resume_session`'s prior bug: it
/// hardcoded a bare `"tddy-coder"` fallback that only resolves when the binary happens to be on
/// `PATH`, unlike this method's `allowed_tools`-driven default, e.g. `"target/debug/tddy-coder"`
/// in dev — a session resumed after its metadata never recorded an explicit `tool` value failed
/// to spawn with "No such file or directory").
#[cfg(test)]
mod default_tool_path_tests {
    use super::*;
    use crate::access::AllowedTool;

    #[test]
    fn default_tool_path_uses_the_first_configured_allowed_tool() {
        // Given — dev.daemon.yaml's real shape: a debug-build tool path configured first
        let config = DaemonConfig {
            allowed_tools: vec![AllowedTool {
                path: "target/debug/tddy-coder".to_string(),
                label: Some("tddy-coder (debug)".to_string()),
            }],
            ..Default::default()
        };

        // When
        let default_path = config.default_tool_path();

        // Then
        assert_eq!(default_path, "target/debug/tddy-coder");
    }

    #[test]
    fn default_tool_path_falls_back_to_a_bare_binary_name_when_no_tools_are_configured() {
        // Given — no allowed_tools configured at all
        let config = DaemonConfig {
            allowed_tools: vec![],
            ..Default::default()
        };

        // When
        let default_path = config.default_tool_path();

        // Then
        assert_eq!(default_path, "tddy-coder");
    }
}

#[cfg(test)]
mod telegram_env_tests {
    use super::*;
    use crate::env_overrides::merge_telegram_env;

    #[test]
    fn token_from_env_creates_telegram_and_enables_by_default() {
        let mut c = DaemonConfig::default();
        merge_telegram_env(&mut c, Some("tok"), None, None);
        let tg = c.telegram.as_ref().expect("telegram");
        assert_eq!(tg.bot_token, "tok");
        assert!(tg.enabled);
        assert!(tg.chat_ids.is_empty());
    }

    #[test]
    fn token_override_on_existing_yaml_does_not_auto_enable() {
        let mut c = DaemonConfig {
            telegram: Some(TelegramConfig {
                enabled: false,
                bot_token: "old".to_string(),
                chat_ids: vec![1],
            }),
            ..Default::default()
        };
        merge_telegram_env(&mut c, Some("new"), None, None);
        let tg = c.telegram.as_ref().expect("telegram");
        assert_eq!(tg.bot_token, "new");
        assert!(!tg.enabled);
        assert_eq!(tg.chat_ids, vec![1]);
    }

    #[test]
    fn chat_ids_from_env_merge_into_existing_block() {
        let mut c = DaemonConfig {
            telegram: Some(TelegramConfig {
                enabled: true,
                bot_token: "t".to_string(),
                chat_ids: vec![1],
            }),
            ..Default::default()
        };
        merge_telegram_env(&mut c, None, Some("-100, 42"), None);
        let tg = c.telegram.as_ref().expect("telegram");
        assert_eq!(tg.chat_ids, vec![-100, 42]);
    }

    #[test]
    fn enabled_false_disables_even_when_created_from_env_token() {
        let mut c = DaemonConfig::default();
        merge_telegram_env(&mut c, Some("tok"), None, Some("false"));
        let tg = c.telegram.as_ref().expect("telegram");
        assert_eq!(tg.bot_token, "tok");
        assert!(!tg.enabled);
    }
}

#[cfg(test)]
mod spawn_timeout_tests {
    use super::*;

    #[test]
    fn default_spawn_worker_request_timeout_is_300_seconds() {
        let c = DaemonConfig::default();
        assert_eq!(c.spawn_worker_request_timeout_secs, 300);
        assert_eq!(c.spawn_worker_request_timeout().as_secs(), 300);
    }

    #[test]
    fn spawn_worker_request_timeout_clamps_zero_to_one_second() {
        let c = DaemonConfig {
            spawn_worker_request_timeout_secs: 0,
            ..Default::default()
        };
        assert_eq!(c.spawn_worker_request_timeout().as_secs(), 1);
    }

    #[test]
    fn the_session_start_timeout_defaults_to_ten_minutes() {
        let c = DaemonConfig::default();
        assert_eq!(c.session_start_timeout_secs, 600);
        assert_eq!(c.session_start_timeout(), Duration::from_secs(600));
    }

    #[test]
    fn a_daemon_yaml_without_a_session_start_timeout_gets_the_default() {
        let c: DaemonConfig = serde_yaml::from_str("{}").expect("an empty config parses");
        assert_eq!(c.session_start_timeout(), Duration::from_secs(600));
    }

    #[test]
    fn a_zero_session_start_timeout_is_clamped() {
        let c = DaemonConfig {
            session_start_timeout_secs: 0,
            ..Default::default()
        };
        assert_eq!(c.session_start_timeout(), Duration::from_secs(1));
    }

    #[test]
    fn common_room_set_metadata_budget_defaults_to_60_seconds() {
        let c = DaemonConfig::default();
        assert_eq!(c.common_room_set_metadata_attempt_budget().as_secs(), 60);
        let c = DaemonConfig {
            livekit: Some(LiveKitConfig::default()),
            ..Default::default()
        };
        assert_eq!(
            c.livekit
                .as_ref()
                .unwrap()
                .common_room_set_metadata_timeout_secs,
            60
        );
        assert_eq!(c.common_room_set_metadata_attempt_budget().as_secs(), 60);
    }

    #[test]
    fn common_room_set_metadata_budget_clamps_zero_to_one_second() {
        let c = DaemonConfig {
            livekit: Some(LiveKitConfig {
                common_room_set_metadata_timeout_secs: 0,
                ..LiveKitConfig::default()
            }),
            ..Default::default()
        };
        assert_eq!(c.common_room_set_metadata_attempt_budget().as_secs(), 1);
    }

    #[test]
    fn ice_gathering_defaults_to_gather_once() {
        let c = DaemonConfig::default();
        let livekit = c.livekit.unwrap_or_default();
        assert_eq!(
            livekit.ice_gathering,
            IceGathering::GatherOnce,
            "continual gathering leaks the superseded ICE sockets on every network change \
             (livekit/rust-sdks#1512), so the safe value must be the default"
        );
    }

    #[test]
    fn ice_gathering_parses_both_values_from_yaml() {
        // Given
        let once: DaemonConfig = serde_yaml::from_str("livekit:\n  ice_gathering: gather_once\n")
            .expect("gather_once parses");
        let continually: DaemonConfig =
            serde_yaml::from_str("livekit:\n  ice_gathering: gather_continually\n")
                .expect("gather_continually parses");

        // Then
        assert_eq!(
            once.livekit.as_ref().unwrap().ice_gathering,
            IceGathering::GatherOnce
        );
        assert_eq!(
            continually.livekit.as_ref().unwrap().ice_gathering,
            IceGathering::GatherContinually
        );
    }

    #[test]
    fn codex_oauth_loopback_proxy_eligible_defaults_true() {
        let c = DaemonConfig::default();
        assert!(c.codex_oauth_loopback_proxy_eligible);
    }
}

#[cfg(test)]
mod sandbox_config_tests {
    use super::*;

    /// The per-OS config file wins over the generic one when both are present.
    #[test]
    fn per_os_sandbox_config_takes_precedence_over_generic() {
        let base = Path::new("/cfg");
        // Both present → per-OS wins.
        let got = resolve_sandbox_config_path_with(base, "darwin", None, |p| {
            p == Path::new("/cfg/claude-sandbox.darwin.yaml")
                || p == Path::new("/cfg/claude-sandbox.yaml")
        });
        assert_eq!(got, Some(PathBuf::from("/cfg/claude-sandbox.darwin.yaml")));
        // Only generic present → generic.
        let got = resolve_sandbox_config_path_with(base, "darwin", None, |p| {
            p == Path::new("/cfg/claude-sandbox.yaml")
        });
        assert_eq!(got, Some(PathBuf::from("/cfg/claude-sandbox.yaml")));
    }

    /// The env override wins when it points at an existing file; a missing env target is skipped in
    /// favour of the per-OS/generic search. Absent everything → `None` (defaults).
    #[test]
    fn sandbox_config_env_override_and_absence() {
        let base = Path::new("/cfg");
        // Env points at an existing file → used as-is.
        let got =
            resolve_sandbox_config_path_with(base, "darwin", Some("/explicit/cfg.yaml"), |p| {
                p == Path::new("/explicit/cfg.yaml")
            });
        assert_eq!(got, Some(PathBuf::from("/explicit/cfg.yaml")));
        // Env set but missing → falls through to the per-OS file.
        let got =
            resolve_sandbox_config_path_with(base, "darwin", Some("/explicit/missing.yaml"), |p| {
                p == Path::new("/cfg/claude-sandbox.darwin.yaml")
            });
        assert_eq!(got, Some(PathBuf::from("/cfg/claude-sandbox.darwin.yaml")));
        // Nothing exists → None.
        let got = resolve_sandbox_config_path_with(base, "darwin", None, |_| false);
        assert_eq!(got, None);
    }

    /// On macOS the OS token is the repo's `"darwin"` (not Rust's `"macos"`).
    #[test]
    #[cfg(target_os = "macos")]
    fn os_token_is_darwin_on_macos() {
        assert_eq!(sandbox_config_os_token(), "darwin");
    }

    /// Wrapper-shim `bin` dirs (Superset) are recognised so PATH resolution skips them; real
    /// install dirs are not.
    #[test]
    fn recognises_wrapper_shim_dirs() {
        assert!(is_wrapper_shim_dir(Path::new("/Users/x/.superset/bin")));
        assert!(is_wrapper_shim_dir(Path::new(
            "/Users/x/.superset-worktrees/proj/bin"
        )));
        assert!(!is_wrapper_shim_dir(Path::new("/Users/x/.local/bin")));
        assert!(!is_wrapper_shim_dir(Path::new("/usr/bin")));
        // Only the `bin` leaf under a `.superset*` component counts.
        assert!(!is_wrapper_shim_dir(Path::new("/Users/x/.superset/lib")));
    }
}

#[cfg(test)]
mod harness_binary_resolution_tests {
    use super::*;

    /// Host auto-resolution finds `agent` under the target user's `~/.local/bin` and returns it as
    /// an **absolute** path (mirroring `find_real_claude_on_host`), so the impersonated child execs
    /// a fully-qualified path and never needs a PATH lookup. Hermetic: a tempdir stands in for the
    /// user's home — no real OS user or install path is hardcoded.
    #[test]
    fn find_real_agent_prefers_local_bin_and_returns_an_absolute_path() {
        // Given — a home directory whose ~/.local/bin holds an executable `agent`
        let home = tempfile::tempdir().unwrap();
        let bin_dir = home.path().join(".local/bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let agent = bin_dir.join("agent");
        std::fs::write(&agent, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&agent, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        // When — resolving the real host agent for that home, with no extra PATH dirs
        let resolved = agent_cli::find_real_harness_in(
            &tddy_fs_testing::DiskFs,
            "agent",
            Some(home.path()),
            &[],
        );

        // Then — it is located there, as the absolute path under ~/.local/bin
        assert_eq!(resolved.as_deref(), Some(agent.as_path()));
    }

    /// When `~/.local/bin/agent` is absent, resolution scans the supplied PATH dirs (skipping
    /// wrapper-shim dirs) and still returns an absolute path — never a bare name.
    #[test]
    fn find_real_agent_falls_back_to_path_dirs_as_an_absolute_path() {
        // Given — no ~/.local/bin/agent, but an `agent` on a PATH dir
        let home = tempfile::tempdir().unwrap();
        let path_dir = tempfile::tempdir().unwrap();
        let agent = path_dir.path().join("agent");
        std::fs::write(&agent, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&agent, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        // When — resolving with that dir on the search path
        let resolved = agent_cli::find_real_harness_in(
            &tddy_fs_testing::DiskFs,
            "agent",
            Some(home.path()),
            &[path_dir.path().to_path_buf()],
        );

        // Then — the PATH-dir binary is returned as an absolute path
        assert_eq!(resolved.as_deref(), Some(agent.as_path()));
    }

    /// A harness binary that is neither `agent` nor `claude` (e.g. `muse`) resolves the same way:
    /// the user's `~/.local/bin` first, then the supplied PATH dirs — the resolution a bare
    /// default name needs on a systemd daemon, whose own `PATH` never holds the user-local dirs.
    #[test]
    fn find_real_harness_resolves_any_bare_harness_name() {
        // Given — a home directory whose ~/.local/bin holds an executable `muse`
        let home = tempfile::tempdir().unwrap();
        let bin_dir = home.path().join(".local/bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let muse = bin_dir.join("muse");
        std::fs::write(&muse, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&muse, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        // When — resolving the harness by its bare name for that home
        let resolved =
            find_real_harness_in(&tddy_fs_testing::DiskFs, "muse", Some(home.path()), &[]);

        // Then — it is located there, as the absolute path under ~/.local/bin
        assert_eq!(resolved.as_deref(), Some(muse.as_path()));
    }

    /// A configured binary that already names a path is taken verbatim; a bare name goes through
    /// the host lookup, and a name nothing finds is left bare so the spawner's error names it.
    #[test]
    fn harness_binary_resolution_takes_a_path_verbatim_and_resolves_a_bare_name() {
        // Given — a lookup that finds the bare name under a user's local bin dir
        let find = |name: &str| Some(PathBuf::from("/home/u/.local/bin").join(name));

        // When — resolving a configured path and a bare name
        // Then — the path passes through; the bare name resolves
        assert_eq!(
            resolve_harness_binary_name("/opt/muse/bin/muse".to_string(), find),
            "/opt/muse/bin/muse"
        );
        assert_eq!(
            resolve_harness_binary_name("muse".to_string(), find),
            "/home/u/.local/bin/muse"
        );

        // And a bare name nothing finds is left as it is named
        assert_eq!(
            resolve_harness_binary_name("muse".to_string(), |_| None),
            "muse"
        );
    }
}

#[cfg(test)]
mod web_debug_mask_tests {
    use super::*;

    #[test]
    fn debug_mask_defaults_to_none() {
        let c = DaemonConfig::default();
        assert!(c.debug.is_none());
    }

    #[test]
    fn debug_mask_absent_in_yaml_is_none() {
        let yaml = "
users:
  - github_user: u
    os_user: u
";
        let c: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");
        assert!(c.debug.is_none());
    }

    #[test]
    fn debug_mask_parses_from_yaml() {
        let yaml = "
debug: \"tddy:term:*\"
users:
  - github_user: u
    os_user: u
";
        let c: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");
        assert_eq!(c.debug.as_deref(), Some("tddy:term:*"));
    }
}

#[cfg(test)]
mod git_config_tests {
    use super::*;

    #[test]
    fn git_ssh_command_absent_is_none() {
        let yaml = "
users:
  - github_user: u
    os_user: u
";
        let c: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");
        assert!(c.git.is_none(), "git section must be absent by default");
    }

    #[test]
    fn git_ssh_command_parses_from_yaml() {
        let yaml = "
git:
  ssh_command: \"/usr/bin/ssh -o BatchMode=yes -o ConnectTimeout=10\"
users:
  - github_user: u
    os_user: u
";
        let c: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");
        let git = c.git.as_ref().expect("git section must be present");
        assert_eq!(
            git.ssh_command.as_deref(),
            Some("/usr/bin/ssh -o BatchMode=yes -o ConnectTimeout=10")
        );
    }

    #[test]
    fn git_section_present_but_ssh_command_absent_is_none() {
        let yaml = "
git: {}
users:
  - github_user: u
    os_user: u
";
        let c: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");
        let git = c.git.as_ref().expect("git section must be present");
        assert!(git.ssh_command.is_none());
    }

    #[test]
    fn resolves_local_identity_from_a_mapped_peer_uid() {
        // Given — github user octocat maps to os_user dev1, and peer uid 1002 resolves to "dev1"
        let yaml = "
users:
  - github_user: octocat
    os_user: dev1
";
        let config: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");

        // When
        let identity =
            config.local_identity_for_uid(1002, |uid| (uid == 1002).then(|| "dev1".to_string()));

        // Then
        let mapping = identity.expect("uid 1002 must map to a configured user");
        assert_eq!(mapping.github_user, "octocat");
        assert_eq!(mapping.os_user, "dev1");
    }

    #[test]
    fn rejects_local_identity_for_an_unmapped_peer_uid() {
        // Given — a config with one user; the peer uid resolves to a username in no mapping
        let yaml = "
users:
  - github_user: octocat
    os_user: dev1
";
        let config: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");

        // When
        let identity = config.local_identity_for_uid(4242, |_| Some("stranger".to_string()));

        // Then
        assert!(identity.is_none());
    }

    #[test]
    fn mints_a_login_for_a_mapped_peer_uid() {
        // Given — octocat maps to os_user dev1; peer uid 1002 resolves to "dev1"
        let yaml = "
users:
  - github_user: octocat
    os_user: dev1
";
        let config: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");

        // When
        let login =
            config.local_token_login_for_uid(1002, |uid| (uid == 1002).then(|| "dev1".to_string()));

        // Then
        assert_eq!(login.as_deref(), Some("octocat"));
    }

    #[test]
    fn no_login_for_an_unmapped_peer_uid() {
        // Given
        let yaml = "
users:
  - github_user: octocat
    os_user: dev1
";
        let config: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");

        // When — the peer uid resolves to a username in no mapping
        let login = config.local_token_login_for_uid(4242, |_| Some("stranger".to_string()));

        // Then
        assert!(login.is_none());
    }
}

#[cfg(test)]
mod livekit_enabled_tests {
    use super::*;

    /// A daemon whose YAML carries `livekit_yaml` verbatim.
    fn a_daemon_configured_with(livekit_yaml: &str) -> DaemonConfig {
        serde_yaml::from_str(livekit_yaml).expect("the daemon fixture did not parse")
    }

    /// A complete LiveKit block — url, key, secret and room — with `enabled_line` spliced in.
    fn a_complete_livekit_block_with(enabled_line: &str) -> String {
        format!(
            "livekit:\n{enabled_line}  url: ws://127.0.0.1:7880\n  api_key: devkey\n  \
             api_secret: the-secret\n  common_room: tddy-lobby\n"
        )
    }

    #[test]
    fn reads_a_livekit_block_that_omits_enabled_as_disabled() {
        // Given a complete LiveKit block written before the flag existed
        let config = a_daemon_configured_with(&a_complete_livekit_block_with(""));

        // When the operator's switch is read
        let livekit = config.livekit.expect("the fixture has a livekit block");

        // Then it is off: the common room is opt-in, so a block that never said "join" does not
        assert!(
            !livekit.enabled,
            "a livekit block with no `enabled` key was read as switched on"
        );
    }

    #[test]
    fn reads_a_livekit_block_that_says_enabled_true_as_enabled() {
        // Given a complete LiveKit block the operator switched on
        let config = a_daemon_configured_with(&a_complete_livekit_block_with("  enabled: true\n"));

        // When the operator's switch is read
        let livekit = config.livekit.expect("the fixture has a livekit block");

        // Then it is on
        assert!(
            livekit.enabled,
            "`enabled: true` was not read as switched on"
        );
    }

    #[test]
    fn keeps_the_url_key_secret_and_room_when_livekit_is_switched_off() {
        // Given a complete LiveKit block the operator switched off
        let config = a_daemon_configured_with(&a_complete_livekit_block_with("  enabled: false\n"));

        // When the block is read
        let livekit = config.livekit.expect("the fixture has a livekit block");

        // Then everything needed to switch it back on is still there. "Off" is a flag, never the
        // deletion of a working block — that is the whole point of the switch.
        assert_eq!(
            (
                livekit.url.as_deref(),
                livekit.api_key.as_deref(),
                livekit.api_secret.as_deref(),
                livekit.common_room.as_deref()
            ),
            (
                Some("ws://127.0.0.1:7880"),
                Some("devkey"),
                Some("the-secret"),
                Some("tddy-lobby")
            )
        );
    }

    #[test]
    fn writes_the_enabled_flag_back_so_a_saved_config_says_what_it_was_told() {
        // Given a LiveKit block switched on
        let config = a_daemon_configured_with(&a_complete_livekit_block_with("  enabled: true\n"));

        // When it is serialised back to YAML, as an update to the daemon's own file does
        let yaml = serde_yaml::to_string(&config).expect("the config did not serialise");

        // Then the flag is in the file. `deny_unknown_fields` means the key and the field must
        // travel together, so a flag that never reached the file would be silently lost.
        assert!(
            yaml.contains("enabled: true"),
            "the enabled flag was not written back:\n{yaml}"
        );
    }

    #[test]
    fn calls_the_common_room_switched_on_when_the_operator_enabled_it() {
        // Given a LiveKit block the operator switched on
        let config = a_daemon_configured_with(&a_complete_livekit_block_with("  enabled: true\n"));

        // When the one predicate every join path asks is asked
        let enabled = LiveKitConfig::common_room_enabled(config.livekit.as_ref());

        // Then it says so
        assert!(enabled, "an enabled livekit block was called switched off");
    }

    #[test]
    fn calls_the_common_room_switched_off_when_the_operator_disabled_it() {
        // Given a complete LiveKit block the operator switched off
        let config = a_daemon_configured_with(&a_complete_livekit_block_with("  enabled: false\n"));

        // When the one predicate every join path asks is asked
        let enabled = LiveKitConfig::common_room_enabled(config.livekit.as_ref());

        // Then it says so, even though every credential is present
        assert!(
            !enabled,
            "a complete but disabled livekit block was called switched on"
        );
    }

    #[test]
    fn calls_the_common_room_switched_off_when_there_is_no_livekit_block_at_all() {
        // Given a daemon that was never configured for LiveKit
        let config = a_daemon_configured_with("listen:\n  web_port: 8899\n");

        // When the one predicate every join path asks is asked
        let enabled = LiveKitConfig::common_room_enabled(config.livekit.as_ref());

        // Then it says off — an absent block behaves exactly as it always has
        assert!(!enabled, "an absent livekit block was called switched on");
    }
}

#[cfg(test)]
mod peer_forward_timeout_tests {
    use super::*;

    #[test]
    fn the_peer_forward_deadline_defaults_to_thirty_seconds() {
        let c = DaemonConfig::default();
        assert_eq!(c.peer_forward_timeout().as_secs(), 30);
    }

    #[test]
    fn the_peer_forward_deadline_is_read_from_the_daemon_yaml() {
        let c: DaemonConfig = serde_yaml::from_str("peer_forward_timeout_secs: 2\n").expect("yaml");
        assert_eq!(c.peer_forward_timeout().as_secs(), 2);
    }

    #[test]
    fn a_zero_peer_forward_deadline_is_clamped_to_one_second() {
        let c = DaemonConfig {
            peer_forward_timeout_secs: 0,
            ..Default::default()
        };
        assert_eq!(c.peer_forward_timeout().as_secs(), 1);
    }
}

#[cfg(test)]
mod livekit_public_url_tests {
    use super::*;
    use rstest::rstest;

    /// A complete LiveKit block whose `public_url` line is `public_url_value` verbatim.
    fn a_daemon_whose_public_url_is(public_url_value: &str) -> DaemonConfig {
        serde_yaml::from_str(&format!(
            "livekit:\n  enabled: true\n  url: wss://livekit.example.com:7883\n  \
             public_url: {public_url_value}\n  api_key: devkey\n  api_secret: the-secret\n  \
             common_room: tddy-lobby\n"
        ))
        .expect("the daemon fixture did not parse")
    }

    #[rstest]
    #[case::empty("''")]
    #[case::whitespace("'   '")]
    fn reads_a_blank_public_url_as_absent(#[case] public_url_value: &str) {
        // Given a LiveKit block whose public URL was saved blank
        let config = a_daemon_whose_public_url_is(public_url_value);

        // When the block is read
        let livekit = config.livekit.expect("the fixture has a livekit block");

        // Then there is no public URL, so every reader falls back to `url`
        assert_eq!(livekit.public_url, None);
    }

    #[test]
    fn writes_no_public_url_key_back_when_the_stored_one_was_blank() {
        // Given a LiveKit block whose public URL was saved blank
        let config = a_daemon_whose_public_url_is("''");

        // When it is serialised back to YAML, as an update to the daemon's own file does
        let yaml = serde_yaml::to_string(&config).expect("the config did not serialise");

        // Then the key is gone rather than carried forward as an empty string
        assert!(
            !yaml.contains("public_url"),
            "a blank public_url was written back:\n{yaml}"
        );
    }
}
