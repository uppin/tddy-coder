//! The daemon config's kernel side: the values live in the `tddy-daemon-kernel-config` library
//! ([`tddy_daemon_kernel_config`], re-exported here so every `crate::config::` path in the daemon
//! and its subsystems keeps resolving); what reads the process environment or maps a config value
//! onto a consuming crate's type stays here, beside those consumers.
//!
//! - [`apply_telegram_env_overrides`], [`apply_oauth_loopback_proxy_env_override`] and
//!   [`apply_timing_env_overrides`] — the `TDDY_*` layer over a loaded config (the pure merge
//!   rules are the library's; reading the environment is the kernel's).
//! - [`local_socket_path`] — the `XDG_RUNTIME_DIR` fallback the socket binds at.
//! - [`sandbox_cgroup_config`], [`agent_warmup_options`] and [`toolchain`] — the config-to-crate
//!   mappings, so the config library names no sandbox, discovery or toolchain type.

pub use tddy_daemon_kernel_config::*;

use crate::toolchain::TddyToolchain;
use std::path::PathBuf;
use std::time::Duration;

/// Merge Telegram settings from process environment (after YAML load).
///
/// Variables:
/// - `TDDY_TELEGRAM_BOT_TOKEN` — Bot API token; when set, assigns the token. If there was no
///   `telegram:` block in YAML, a new block is created.
/// - `TDDY_TELEGRAM_CHAT_IDS` — Comma-separated chat ids (e.g. `-1001234567890,123456`).
/// - `TDDY_TELEGRAM_ENABLED` — `true`/`false`/`1`/`0`/`yes`/`no`/`on`/`off` (case-insensitive).
///
/// When a new `telegram` block is created solely because `TDDY_TELEGRAM_BOT_TOKEN` is set,
/// `enabled` defaults to `true` unless `TDDY_TELEGRAM_ENABLED` is set. When merging into an
/// existing YAML `telegram` block, `enabled` is not changed by the token alone (set
/// `TDDY_TELEGRAM_ENABLED` explicitly).
pub fn apply_telegram_env_overrides(config: &mut DaemonConfig) {
    let bot_token = tddy_core::spawn_env::env_non_empty("TDDY_TELEGRAM_BOT_TOKEN");
    let chat_ids_csv = tddy_core::spawn_env::env_non_empty("TDDY_TELEGRAM_CHAT_IDS");
    let enabled = tddy_core::spawn_env::env_non_empty("TDDY_TELEGRAM_ENABLED");
    env_overrides::merge_telegram_env(
        config,
        bot_token.as_deref(),
        chat_ids_csv.as_deref(),
        enabled.as_deref(),
    );
}

/// Override [`DaemonConfig::codex_oauth_loopback_proxy_eligible`] from
/// `TDDY_CODEX_OAUTH_LOOPBACK_PROXY_ELIGIBLE` (`true`/`false`/`1`/`0`/`yes`/`no`/`on`/`off`,
/// case-insensitive). Call after YAML load.
pub fn apply_oauth_loopback_proxy_env_override(config: &mut DaemonConfig) {
    if let Some(s) = tddy_core::spawn_env::env_non_empty("TDDY_CODEX_OAUTH_LOOPBACK_PROXY_ELIGIBLE")
    {
        if let Some(b) = env_overrides::parse_env_bool(&s) {
            config.codex_oauth_loopback_proxy_eligible = b;
        } else {
            log::warn!(
                target: "tddy_daemon::config",
                "TDDY_CODEX_OAUTH_LOOPBACK_PROXY_ELIGIBLE: expected true/false/1/0/yes/no/on/off, ignoring"
            );
        }
    }
}

/// Override the spawn-startup watch and the warm-up budget from the environment — the last
/// layer of `defaults ← daemon.yaml ← TDDY_*`. Call after YAML load.
///
/// All seven take a whole number; an unparseable value warns and keeps the file/default value:
/// - `TDDY_SPAWN_STARTUP_GRACE_PERIOD_MS`
/// - `TDDY_SPAWN_STARTUP_POLL_INTERVAL_MS`
/// - `TDDY_AGENT_WARMUP_TIMEOUT_SECS`
/// - `TDDY_AGENT_WARMUP_RETRY_INTERVAL_MS`
/// - `TDDY_AGENT_WARMUP_REQUEST_TIMEOUT_SECS`
/// - `TDDY_SESSION_ROOM_POLL_INTERVAL_MS`
/// - `TDDY_SESSION_ROOM_GIT_TIMEOUT_MS`
///
/// The two session-room values are additionally refused below
/// [`tddy_daemon_kernel_config::timings::MIN_WORKTREE_ROOM_INTERVAL_MS`], the same floor the YAML
/// section is loaded under — a floor an environment variable could step under would not be one.
pub fn apply_timing_env_overrides(config: &mut DaemonConfig) {
    env_overrides::merge_timing_env(config, tddy_core::spawn_env::env_non_empty);
}

/// Resolve the path the local Unix-domain socket binds at. Uses the explicit `local.socket_path`
/// when configured; otherwise `${XDG_RUNTIME_DIR}/tddy-daemon.sock`, falling back to
/// `/run/tddy-daemon.sock` when `XDG_RUNTIME_DIR` is unset.
pub fn local_socket_path(config: &DaemonConfig) -> PathBuf {
    if let Some(path) = &config.local.socket_path {
        return path.clone();
    }
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run"));
    runtime_dir.join("tddy-daemon.sock")
}

/// Map the optional `sandbox_cgroup:` section onto the cgroups backend's
/// [`tddy_sandbox_api::api::CgroupConfig`]. An absent section yields defaults (empty `CgroupConfig`), so
/// the backend derives everything at runtime. Only the delegation fields map here; the
/// default-limit overrides feed the plan's `ResourceLimits` fallback separately.
pub fn sandbox_cgroup_config(config: &DaemonConfig) -> tddy_sandbox_api::api::CgroupConfig {
    match &config.sandbox_cgroup {
        Some(sc) => tddy_sandbox_api::api::CgroupConfig {
            base_override: sc.base_path.clone(),
            mount_root: sc.mount_root.clone(),
            controllers: sc.controllers.clone(),
            supervisor_leaf: sc.supervisor_leaf.clone(),
        },
        None => tddy_sandbox_api::api::CgroupConfig::default(),
    }
}

/// The warm-up gate's timing budget, in the form `tddy_discovery` takes it.
///
/// On a default config this is exactly `WarmupOptions::default()` — the config path is a way
/// to say something different, not a change of production behaviour.
pub fn agent_warmup_options(
    config: &DaemonConfig,
) -> tddy_discovery_api::api::warmup::WarmupOptions {
    tddy_discovery_api::api::warmup::WarmupOptions {
        timeout: Duration::from_secs(config.agent_warmup.timeout_secs.max(1)),
        retry_interval: Duration::from_millis(config.agent_warmup.retry_interval_ms.max(1)),
        request_timeout: Duration::from_secs(config.agent_warmup.request_timeout_secs.max(1)),
    }
}

/// This deployment's tddy toolchain — where its binaries are, resolved absolutely.
///
/// Never derived from `allowed_tools`: that list is the operator's menu of `tddy-coder`
/// builds, not a statement about where the toolchain lives.
pub fn toolchain(config: &DaemonConfig) -> TddyToolchain {
    TddyToolchain::resolve(config.toolchain_dir.as_deref())
}

#[cfg(test)]
mod startup_and_warmup_timing_tests {
    use super::*;

    use crate::config::env_overrides::merge_timing_env;
    use tddy_discovery_api::api::warmup::WarmupOptions;

    fn a_daemon_configured_by(yaml: &str) -> DaemonConfig {
        serde_yaml::from_str(yaml).expect("parse daemon config")
    }

    #[test]
    fn a_default_configuration_watches_a_spawn_for_half_a_second() {
        // Given a daemon configured with nothing at all
        let config = DaemonConfig::default();

        // Then the startup watch keeps the values the spawner used before they were configurable
        assert_eq!(
            config.spawn_startup_grace_period(),
            Duration::from_millis(500)
        );
        assert_eq!(
            config.spawn_startup_poll_interval(),
            Duration::from_millis(25)
        );
    }

    #[test]
    fn a_default_configuration_warms_agents_up_on_the_library_defaults() {
        // Given a daemon configured with nothing at all
        let config = DaemonConfig::default();

        // Then the warm-up gate gets exactly the budget it had before it was configurable —
        // making the knob a way to say something else, not a change of production behaviour
        assert_eq!(agent_warmup_options(&config), WarmupOptions::default());
    }

    #[test]
    fn a_yaml_startup_watch_overrides_the_defaults() {
        // Given a daemon YAML naming its own startup watch
        let config = a_daemon_configured_by(
            "spawn_startup_grace_period_ms: 2500\nspawn_startup_poll_interval_ms: 100\n",
        );

        // Then both values come from the file
        assert_eq!(
            config.spawn_startup_grace_period(),
            Duration::from_millis(2500)
        );
        assert_eq!(
            config.spawn_startup_poll_interval(),
            Duration::from_millis(100)
        );
    }

    #[test]
    fn a_target_agent_is_given_a_minute_to_start_by_default() {
        // Given a daemon YAML that says nothing about target starts
        let config = DaemonConfig::default();

        // Then an agent on a target has a minute to be started there: a Coder workspace's
        // terminal alone takes ~10 s to run its command
        assert_eq!(config.remote_agent_start_timeout(), Duration::from_secs(60));
    }

    #[test]
    fn a_yaml_target_start_timeout_overrides_the_default() {
        // Given a daemon YAML naming its own target start timeout
        let config = a_daemon_configured_by("remote_agent_start_timeout_secs: 120\n");

        // Then the value comes from the file
        assert_eq!(
            config.remote_agent_start_timeout(),
            Duration::from_secs(120)
        );
    }

    #[test]
    fn a_zero_target_start_timeout_is_clamped_to_one_second() {
        // Given a daemon YAML asking for no time at all
        let config = a_daemon_configured_by("remote_agent_start_timeout_secs: 0\n");

        // Then the agent still has a second to be started
        assert_eq!(config.remote_agent_start_timeout(), Duration::from_secs(1));
    }

    #[test]
    fn a_yaml_warmup_section_overrides_the_defaults() {
        // Given a daemon YAML naming its own warm-up budget
        let config = a_daemon_configured_by(
            "agent_warmup:\n  timeout_secs: 5\n  retry_interval_ms: 50\n  request_timeout_secs: 3\n",
        );

        // Then the gate is handed that budget
        assert_eq!(
            agent_warmup_options(&config),
            WarmupOptions {
                timeout: Duration::from_secs(5),
                retry_interval: Duration::from_millis(50),
                request_timeout: Duration::from_secs(3),
            }
        );
    }

    #[test]
    fn a_partial_warmup_section_keeps_the_default_for_what_it_omits() {
        // Given a daemon YAML naming only the total budget
        let config = a_daemon_configured_by("agent_warmup:\n  timeout_secs: 5\n");

        // Then the omitted fields stay at their production values
        assert_eq!(
            agent_warmup_options(&config),
            WarmupOptions {
                timeout: Duration::from_secs(5),
                ..WarmupOptions::default()
            }
        );
    }

    #[test]
    fn a_zero_startup_watch_is_clamped_to_one_millisecond() {
        // Given a daemon YAML asking for no watch at all
        let config = a_daemon_configured_by(
            "spawn_startup_grace_period_ms: 0\nspawn_startup_poll_interval_ms: 0\n",
        );

        // Then the watch still runs once, rather than dividing by zero or spinning
        assert_eq!(
            config.spawn_startup_grace_period(),
            Duration::from_millis(1)
        );
        assert_eq!(
            config.spawn_startup_poll_interval(),
            Duration::from_millis(1)
        );
    }

    /// A stand-in for the process environment: only the named variables are set.
    fn an_environment_with<'a>(
        vars: &'a [(&'a str, &'a str)],
    ) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        }
    }

    #[test]
    fn an_environment_override_wins_over_the_yaml_it_was_loaded_with() {
        // Given a daemon configured by YAML, and an environment naming other values
        let mut config = a_daemon_configured_by(
            "spawn_startup_grace_period_ms: 2500\nagent_warmup:\n  timeout_secs: 60\n",
        );

        // When the environment layer is applied
        merge_timing_env(
            &mut config,
            an_environment_with(&[
                ("TDDY_SPAWN_STARTUP_GRACE_PERIOD_MS", "7000"),
                ("TDDY_SPAWN_STARTUP_POLL_INTERVAL_MS", "5"),
                ("TDDY_AGENT_WARMUP_TIMEOUT_SECS", "9"),
                ("TDDY_AGENT_WARMUP_RETRY_INTERVAL_MS", "40"),
                ("TDDY_AGENT_WARMUP_REQUEST_TIMEOUT_SECS", "8"),
            ]),
        );

        // Then the environment values are the ones in effect
        assert_eq!(
            config.spawn_startup_grace_period(),
            Duration::from_millis(7000)
        );
        assert_eq!(
            config.spawn_startup_poll_interval(),
            Duration::from_millis(5)
        );
        assert_eq!(
            agent_warmup_options(&config),
            WarmupOptions {
                timeout: Duration::from_secs(9),
                retry_interval: Duration::from_millis(40),
                request_timeout: Duration::from_secs(8),
            }
        );
    }

    #[test]
    fn an_empty_environment_leaves_the_yaml_values_alone() {
        // Given a daemon configured by YAML, and an environment naming none of the knobs
        let mut config = a_daemon_configured_by(
            "spawn_startup_grace_period_ms: 2500\nagent_warmup:\n  timeout_secs: 60\n",
        );

        // When the environment layer is applied
        merge_timing_env(&mut config, an_environment_with(&[]));

        // Then the file's values survive
        assert_eq!(
            config.spawn_startup_grace_period(),
            Duration::from_millis(2500)
        );
        assert_eq!(
            agent_warmup_options(&config).timeout,
            Duration::from_secs(60)
        );
    }

    #[test]
    fn an_unparseable_environment_override_keeps_the_yaml_value() {
        // Given a daemon configured by YAML, and an environment naming a value that is not a number
        let mut config = a_daemon_configured_by("spawn_startup_grace_period_ms: 2500\n");

        // When the environment layer is applied
        merge_timing_env(
            &mut config,
            an_environment_with(&[("TDDY_SPAWN_STARTUP_GRACE_PERIOD_MS", "soon")]),
        );

        // Then the file's value survives rather than silently collapsing to a default
        assert_eq!(
            config.spawn_startup_grace_period(),
            Duration::from_millis(2500)
        );
    }

    /// Writes `yaml` to a file and loads it the way the daemon does, so the load-time checks run.
    /// Every load needs a `users.yaml` beside the config; this fixture's daemon maps nobody.
    fn a_daemon_loaded_from(yaml: &str) -> anyhow::Result<DaemonConfig> {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("daemon.yaml");
        std::fs::write(&path, yaml).expect("write daemon.yaml");
        std::fs::write(dir.path().join("users.yaml"), "[]\n").expect("write users.yaml");
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path)
    }

    #[test]
    fn a_default_configuration_measures_a_hosted_worktree_every_two_seconds() {
        // Given a daemon configured with nothing at all
        let config = DaemonConfig::default();

        // Then a session room keeps the cadence and patience it shipped with — the section is a
        // way to say something else, not a change of production behaviour
        assert_eq!(
            config.session_room_poll_interval(),
            Duration::from_millis(2000)
        );
        assert_eq!(
            config.session_room_git_timeout(),
            Duration::from_millis(5000)
        );
    }

    #[test]
    fn a_yaml_session_room_section_overrides_the_defaults() {
        // Given a daemon YAML naming its own cadence and patience
        let config = a_daemon_loaded_from(
            "session_room:\n  poll_interval_ms: 500\n  git_timeout_ms: 1500\n",
        )
        .expect("a configuration above the floor must load");

        // Then both values come from the file
        assert_eq!(
            config.session_room_poll_interval(),
            Duration::from_millis(500)
        );
        assert_eq!(
            config.session_room_git_timeout(),
            Duration::from_millis(1500)
        );
    }

    #[test]
    fn a_session_room_poll_faster_than_the_floor_is_refused_by_name() {
        // Given a daemon YAML asking for a poll interval of zero — the typo that would otherwise
        // become a one-millisecond loop shelling out to git
        let refused = a_daemon_loaded_from("session_room:\n  poll_interval_ms: 0\n")
            .expect_err("a sub-floor poll interval must not load");

        // Then the daemon refuses to start and says which field and which floor, rather than
        // silently running something the operator did not ask for
        let message = format!("{refused:#}");
        assert!(
            message.contains("session_room.poll_interval_ms") && message.contains("100"),
            "the refusal must name the field and the floor; got {message}"
        );
    }

    #[test]
    fn the_running_mapping_is_never_written_into_daemon_yaml() {
        // Given a running config that maps a login — read from users.yaml or enrolled
        let mut config = DaemonConfig::default();
        config.users = LiveUsers::new(vec![crate::config::access::UserMapping {
            github_user: "operator".to_string(),
            os_user: "ops".to_string(),
        }]);

        // When it is serialised, as UpdateConfig writes daemon.yaml
        let written = serde_yaml::to_string(&config).expect("the config serialises");

        // Then no `users:` key is written — the next start would refuse it
        assert!(!written.contains("users:"), "got {written}");
    }

    #[test]
    fn a_users_key_in_daemon_yaml_fails_loading_naming_users_yaml() {
        // Given a daemon.yaml from before `#agent-tools` 31/32, still mapping a login itself
        let refused = a_daemon_loaded_from("users:\n  - github_user: operator\n    os_user: ops\n")
            .expect_err("a users: key must not load");

        // Then the refusal points at the one file the mapping lives in now
        let message = format!("{refused:#}");
        assert!(
            message.contains("`users:`") && message.contains("users.yaml"),
            "the refusal must name the key and users.yaml; got {message}"
        );
    }

    #[test]
    fn a_missing_users_yaml_fails_loading_naming_it() {
        // Given a daemon.yaml with no users.yaml beside it — a deployment no installer rendered
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("daemon.yaml");
        std::fs::write(&path, "listen:\n  web_port: 8899\n").expect("write daemon.yaml");

        // When it is loaded the way the daemon loads it
        let refused = DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path)
            .expect_err("a missing users.yaml must not load");

        // Then the failure names the missing file, never an empty mapping
        let message = format!("{refused:#}");
        assert!(
            message.contains("users.yaml"),
            "the refusal must name users.yaml; got {message}"
        );
    }

    #[test]
    fn a_daemon_yaml_with_a_supervisor_block_is_refused_as_obsolete() {
        // Given a daemon.yaml written before tddy-supervisor told the daemon its socket
        let refused =
            a_daemon_loaded_from("supervisor:\n  socket_path: /run/tddy-supervisor.sock\n")
                .expect_err("an obsolete supervisor block must not load");

        // Then the refusal names the block, says why it is obsolete and what to do, rather than
        // serde's bare "unknown field"
        let message = format!("{refused:#}");
        assert!(
            message.contains("`supervisor:`")
                && message.contains("obsolete")
                && message.contains("Delete the block"),
            "the refusal must name the block and the remedy; got {message}"
        );
    }

    #[test]
    fn a_session_room_git_timeout_below_the_floor_is_refused_too() {
        // Given a daemon YAML whose git budget is too short for git to ever answer in
        let refused =
            a_daemon_loaded_from("session_room:\n  poll_interval_ms: 2000\n  git_timeout_ms: 5\n")
                .expect_err("a sub-floor git timeout must not load");

        // Then it is refused by name, for the same reason
        assert!(
            format!("{refused:#}").contains("session_room.git_timeout_ms"),
            "the refusal must name the offending field"
        );
    }

    #[test]
    fn a_session_room_environment_override_wins_over_the_yaml_it_was_loaded_with() {
        // Given a daemon configured by YAML, and an environment naming other values
        let mut config = a_daemon_configured_by(
            "session_room:\n  poll_interval_ms: 2000\n  git_timeout_ms: 5000\n",
        );

        // When the environment layer is applied
        merge_timing_env(
            &mut config,
            an_environment_with(&[
                ("TDDY_SESSION_ROOM_POLL_INTERVAL_MS", "750"),
                ("TDDY_SESSION_ROOM_GIT_TIMEOUT_MS", "3000"),
            ]),
        );

        // Then the environment values are the ones in effect — the same defaults ← YAML ← TDDY_*
        // layering every other timing knob has
        assert_eq!(
            config.session_room_poll_interval(),
            Duration::from_millis(750)
        );
        assert_eq!(
            config.session_room_git_timeout(),
            Duration::from_millis(3000)
        );
    }

    #[test]
    fn a_session_room_environment_override_below_the_floor_keeps_the_yaml_value() {
        // Given a daemon configured by YAML, and an environment asking for a one-millisecond poll
        let mut config = a_daemon_configured_by("session_room:\n  poll_interval_ms: 2000\n");

        // When the environment layer is applied
        merge_timing_env(
            &mut config,
            an_environment_with(&[("TDDY_SESSION_ROOM_POLL_INTERVAL_MS", "1")]),
        );

        // Then the file's value survives: a floor an environment variable could step under would
        // not be a floor
        assert_eq!(
            config.session_room_poll_interval(),
            Duration::from_millis(2000)
        );
    }

    #[test]
    fn a_zero_warmup_budget_is_clamped_to_one_unit() {
        // Given a daemon YAML asking for a zero warm-up budget
        let config = a_daemon_configured_by(
            "agent_warmup:\n  timeout_secs: 0\n  retry_interval_ms: 0\n  request_timeout_secs: 0\n",
        );

        // Then each budget is clamped to its smallest usable value
        assert_eq!(
            agent_warmup_options(&config),
            WarmupOptions {
                timeout: Duration::from_secs(1),
                retry_interval: Duration::from_millis(1),
                request_timeout: Duration::from_secs(1),
            }
        );
    }
}

#[cfg(test)]
mod sandbox_cgroup_mapping_tests {
    use super::*;

    #[test]
    fn maps_daemon_sandbox_cgroup_config_onto_the_plan_field() {
        // Given — a daemon config with an explicit sandbox_cgroup section
        let yaml = "
sandbox_cgroup:
  base_path: /custom/delegated/base
  controllers: [memory, pids]
  supervisor_leaf: worker
users:
  - github_user: u
    os_user: u
";
        let config: DaemonConfig = serde_yaml::from_str(yaml).expect("parse");

        // When
        let cgroup = sandbox_cgroup_config(&config);

        // Then
        assert_eq!(
            cgroup.base_override,
            Some(std::path::PathBuf::from("/custom/delegated/base"))
        );
        assert_eq!(
            cgroup.controllers,
            vec!["memory".to_string(), "pids".to_string()]
        );
        assert_eq!(cgroup.supervisor_leaf, Some("worker".to_string()));
    }
}
