//! `ssh_keys:` — read here, meant in `tddy-ssh-key` (`#key-unlock` 1/7).
//!
//! When the daemon loads a locked key into an ssh-agent after the operator typed its passphrase,
//! it loads it with `ssh-add -t <lifetime>`. The config reads the lifetime as a plain, optional
//! whole number of seconds; a negative or non-numeric value fails the config load, naming the
//! setting. **What an unset value means is not decided here**: `tddy_ssh_key::KeyLifetime`
//! applies the eight-hour default (operator decision, 2026-12-09).
//!
//! Its own module so the daemon's config file, already far over its size budget, carries the field
//! and nothing more.

/// The `ssh_keys:` block of the daemon's config.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SshKeysConfig {
    /// `ssh_keys.agent_lifetime_seconds` — how long a key the daemon loads stays in the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_lifetime_seconds: Option<u64>,
}

#[cfg(test)]
mod tests {
    use crate::config::DaemonConfig;

    /// The daemon config `yaml` describes, as the daemon's config loader reads it.
    fn a_daemon_config(yaml: &str) -> Result<DaemonConfig, String> {
        let with_a_user = format!("users:\n  - github_user: u\n    os_user: u\n{yaml}");
        serde_yaml::from_str(&with_a_user).map_err(|e| e.to_string())
    }

    #[test]
    fn a_config_naming_no_ssh_keys_block_leaves_the_agent_lifetime_unset() {
        // Given a config with no `ssh_keys:` block
        let yaml = "";

        // When it is read
        let lifetime = a_daemon_config(yaml)
            .map(|config| config.ssh_keys.and_then(|keys| keys.agent_lifetime_seconds));

        // Then the lifetime is left for the loader's default
        assert_eq!(lifetime, Ok(None));
    }

    #[test]
    fn an_agent_lifetime_is_read_as_the_seconds_given() {
        // Given a config keeping loaded keys for half an hour
        let yaml = "ssh_keys:\n  agent_lifetime_seconds: 1800\n";

        // When it is read
        let lifetime = a_daemon_config(yaml)
            .map(|config| config.ssh_keys.and_then(|keys| keys.agent_lifetime_seconds));

        // Then it is 1800 seconds
        assert_eq!(lifetime, Ok(Some(1800)));
    }

    #[test]
    fn a_lifetime_that_is_not_a_whole_number_of_seconds_fails_the_load_naming_the_setting() {
        // Given a lifetime written as a duration string
        let yaml = "ssh_keys:\n  agent_lifetime_seconds: 8h\n";

        // When it is read
        let read = a_daemon_config(yaml);

        // Then the load fails, and says which setting
        let error = read.expect_err("`8h` is not a number of seconds");
        assert!(error.contains("agent_lifetime_seconds"), "{error}");
    }
}
