use crate::access::AllowedTool;
use crate::access::{AllowedAgent, UserMapping};
use crate::default_common_room_set_metadata_timeout_secs;
use crate::users_file::{UsersFileSource, USERS_FILE_NAME};
use crate::DaemonConfig;
use std::time::Duration;

/// Refuse a `supervisor:` block, which a `daemon.yaml` written before `tddy-supervisor` told the
/// daemon its socket still carries.
///
/// Checked on the untyped document, before typed deserialization, so the operator is told the
/// block is obsolete and what to do about it, rather than getting serde's bare `unknown field`.
/// Refusing it, rather than ignoring it, is what keeps a leftover block from quietly looking like
/// a setting that still does something.
fn refuse_obsolete_supervisor_block(contents: &str, path: &std::path::Path) -> anyhow::Result<()> {
    let document: serde_yaml::Value = serde_yaml::from_str(contents)
        .map_err(|e| anyhow::anyhow!("failed to parse config {}: {}", path.display(), e))?;
    let declares_supervisor = document
        .as_mapping()
        .is_some_and(|top_level| top_level.contains_key("supervisor"));
    if declares_supervisor {
        anyhow::bail!(
            "{}: the `supervisor:` block is obsolete — tddy-supervisor now tells the daemon its socket. Delete the block.",
            path.display()
        );
    }
    Ok(())
}

/// Refuse the `claude_cli:`, `cursor_cli:` and `cli_harnesses:` sections (`#agent-tools 12/12`),
/// naming the tool file each moved to. Checked on the untyped document, like the `supervisor:`
/// block, so a leftover section never looks like a setting that still does something.
/// Refuse a `users:` key, which `users.yaml` replaces (`#agent-tools` 31/32). Checked on the
/// untyped document, like the `supervisor:` block, so the operator is told where the mapping
/// lives now rather than getting serde's bare error.
fn refuse_users_key(contents: &str, path: &std::path::Path) -> anyhow::Result<()> {
    let document: serde_yaml::Value = serde_yaml::from_str(contents)
        .map_err(|e| anyhow::anyhow!("failed to parse config {}: {}", path.display(), e))?;
    let declares_users = document
        .as_mapping()
        .is_some_and(|top_level| top_level.contains_key("users"));
    if declares_users {
        anyhow::bail!(
            "{}: the `users:` key is obsolete — the GitHub → OS-user mapping lives in \
             users.yaml beside this file (or the one tddy-supervisor hands over); move the rows \
             there and delete the `users:` key.",
            path.display()
        );
    }
    Ok(())
}

fn refuse_removed_agent_sections(contents: &str, path: &std::path::Path) -> anyhow::Result<()> {
    let document: serde_yaml::Value = serde_yaml::from_str(contents)
        .map_err(|e| anyhow::anyhow!("failed to parse config {}: {}", path.display(), e))?;
    crate::refuse_removed_agent_keys(&document)
        .map_err(|e| anyhow::anyhow!("{}: {}", path.display(), e))
}

impl DaemonConfig {
    /// Default subdirectory under home for cloned project repos when `repos_base_path` is unset.
    pub fn repos_base_path_or_default(&self) -> &str {
        self.repos_base_path.as_deref().unwrap_or("repos")
    }

    /// Load config from a YAML file, reading `users.yaml` from beside it — the unsupervised
    /// layout every installer and dev script renders. A daemon that may have been handed its
    /// mapping by the supervisor loads through [`Self::load_with_users_on`] with the source its
    /// environment names (see the kernel's `users_file::from_environment`).
    pub fn load_on(fs: &dyn tddy_fs_contract::Fs, path: &std::path::Path) -> anyhow::Result<Self> {
        Self::load_with_users_on(
            fs,
            path,
            &UsersFileSource::BesideConfig(path.with_file_name(USERS_FILE_NAME)),
        )
    }

    /// Load config from a YAML file, filling `users:` from `users` — the source this deployment
    /// reads its GitHub → OS-user mapping from. The filesystem port is the only I/O here, and the
    /// mapping source is an argument: this library reads no process environment.
    pub fn load_with_users_on(
        fs: &dyn tddy_fs_contract::Fs,
        path: &std::path::Path,
        users: &UsersFileSource,
    ) -> anyhow::Result<Self> {
        let contents = fs
            .read_to_string(path)
            .map_err(|e| anyhow::anyhow!("failed to read config {}: {}", path.display(), e))?;
        refuse_obsolete_supervisor_block(&contents, path)?;
        refuse_removed_agent_sections(&contents, path)?;
        refuse_users_key(&contents, path)?;
        let mut config: Self = serde_yaml::from_str(&contents)
            .map_err(|e| anyhow::anyhow!("failed to parse config {}: {}", path.display(), e))?;
        config
            .session_room
            .validate()
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        config
            .metrics_store
            .validate()
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        // The mapping lives in users.yaml, filled here from the source this deployment reads:
        // the file the supervisor handed over, or the one beside this config. A missing
        // users.yaml is an error, never an empty mapping (user decision, 2026-11-07): every
        // installer and dev script renders one, so a daemon that finds none was not installed
        // or launched the way this system renders it, and mapping nobody silently would refuse
        // every login without saying why.
        config.users = crate::users_file::load_users_file_on(fs, users)?;
        Ok(config)
    }

    /// Resolve OS user for a GitHub user. Returns None if not mapped.
    pub fn os_user_for_github(&self, github_user: &str) -> Option<String> {
        self.users.os_user_for_github(github_user)
    }

    /// Resolve the local caller's identity from its peer uid (SO_PEERCRED), for the local peer-trust
    /// auth path used by same-host clients (e.g. tddy-sandbox-app). `uid_to_username` maps a uid to
    /// an OS username — injected so this is host-independent and unit-testable — and the result is
    /// matched against a configured `users[]` entry by `os_user`. Returns None when the uid has no
    /// username or no matching user mapping.
    pub fn local_identity_for_uid(
        &self,
        uid: u32,
        uid_to_username: impl Fn(u32) -> Option<String>,
    ) -> Option<UserMapping> {
        let username = uid_to_username(uid)?;
        self.users.mapping_for_os_user(&username)
    }

    /// The GitHub login for a local caller's peer uid (SO_PEERCRED), used to mint its access token
    /// in the local peer-trust auth path. Thin wrapper over [`Self::local_identity_for_uid`].
    pub fn local_token_login_for_uid(
        &self,
        uid: u32,
        uid_to_username: impl Fn(u32) -> Option<String>,
    ) -> Option<String> {
        self.local_identity_for_uid(uid, uid_to_username)
            .map(|m| m.github_user)
    }

    /// List allowed tools with path and label.
    pub fn allowed_tools(&self) -> &[AllowedTool] {
        &self.allowed_tools
    }

    /// The tool path to spawn when nothing more specific was requested — the first configured
    /// `allowed_tools` entry (e.g. `"target/debug/tddy-coder"` in dev), falling back to a bare
    /// `"tddy-coder"` only when no tools are configured at all. Single source of truth: callers
    /// (`StartSession`'s Telegram workflow spawn path, `ResumeSession`'s no-recorded-tool
    /// fallback) must not each hardcode their own default, or they can silently drift apart.
    pub fn default_tool_path(&self) -> String {
        self.allowed_tools
            .first()
            .map(|t| t.path.clone())
            .unwrap_or_else(|| "tddy-coder".to_string())
    }

    /// Allowed agent ids (`StartSession.agent` / `tddy-coder --agent`) and display labels.
    pub fn allowed_agents(&self) -> &[AllowedAgent] {
        &self.allowed_agents
    }

    /// Wall-clock limit for blocking clone/spawn operations (spawn worker or in-process).
    pub fn spawn_worker_request_timeout(&self) -> Duration {
        let secs = self.spawn_worker_request_timeout_secs.max(1);
        Duration::from_secs(secs)
    }

    /// How long a whole session start may take before it is cancelled and failed
    /// `DeadlineExceeded` (see `session_start_timeout_secs`).
    pub fn session_start_timeout(&self) -> Duration {
        let secs = self.session_start_timeout_secs.max(1);
        Duration::from_secs(secs)
    }

    /// How long a forward to a peer daemon waits for its answer (see `peer_forward_timeout_secs`).
    pub fn peer_forward_timeout(&self) -> Duration {
        Duration::from_secs(self.peer_forward_timeout_secs.max(1))
    }

    /// The bound daemon-run remote `git` operations run under: `git.network_timeout_secs`, else
    /// 300 s (`#deaf-peer` 1/5). Applied once at startup with `tddy_core::set_git_network_timeout`.
    pub fn git_network_timeout(&self) -> Duration {
        let secs = self
            .git
            .as_ref()
            .and_then(|git| git.network_timeout_secs)
            // `tddy_git::DEFAULT_GIT_NETWORK_TIMEOUT`: this crate does not depend on `tddy-git`,
            // so the five-minute default lives here too.
            .unwrap_or(300)
            .max(1);
        Duration::from_secs(secs)
    }

    /// How long to watch a freshly spawned session process for an immediate exit.
    pub fn spawn_startup_grace_period(&self) -> Duration {
        Duration::from_millis(self.spawn_startup_grace_period_ms.max(1))
    }

    /// How often that watch polls.
    pub fn spawn_startup_poll_interval(&self) -> Duration {
        Duration::from_millis(self.spawn_startup_poll_interval_ms.max(1))
    }

    /// How long an agent on a session's target may take to be started there (see
    /// `remote_agent_start_timeout_secs`).
    pub fn remote_agent_start_timeout(&self) -> Duration {
        Duration::from_secs(self.remote_agent_start_timeout_secs.max(1))
    }

    /// How often a hosted worktree is measured.
    ///
    /// Not clamped: a value below [`MIN_WORKTREE_ROOM_INTERVAL_MS`] is refused when the config is
    /// loaded, so what an operator wrote is what runs.
    pub fn session_room_poll_interval(&self) -> Duration {
        Duration::from_millis(self.session_room.poll_interval_ms)
    }

    /// Wall-clock budget for one poll's git work. See [`Self::session_room_poll_interval`].
    pub fn session_room_git_timeout(&self) -> Duration {
        Duration::from_millis(self.session_room.git_timeout_ms)
    }

    /// Wall-clock budget for one common-room daemon-advertisement `set_metadata` round (the LiveKit SDK
    /// still uses **5 s per attempt**; we retry until this budget elapses or the publish succeeds).
    pub fn common_room_set_metadata_attempt_budget(&self) -> Duration {
        let secs = self
            .livekit
            .as_ref()
            .map(|l| l.common_room_set_metadata_timeout_secs)
            .unwrap_or_else(default_common_room_set_metadata_timeout_secs)
            .max(1);
        Duration::from_secs(secs)
    }

    /// Validate that this config is suitable for relay mode.
    ///
    /// Relay mode requires the `relay:` section to be present. It does not require
    /// `web_bundle_path` — relay daemons do not serve static files.
    pub fn validate_for_relay(&self) -> anyhow::Result<()> {
        if self.relay.is_some() {
            Ok(())
        } else {
            Err(anyhow::anyhow!("relay section is required in relay mode"))
        }
    }
}
