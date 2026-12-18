//! Brokered SSH-agent discovery and key listing for cross-user supervised hosts
//! (`#supervised-rpi5 3/5`).
//!
//! On a default supervised install (`DAEMON_USER=tddy` != mapped `os_user=mantas`), `/run/user/<uid>`
//! is `0700` owned by `mantas`. In-process `stat` and `UnixStream::connect` fail with `EACCES`.
//! This module brokers discovery and `ssh-add -l` key listing as `os_user` through
//! [`tddy_spawn::brokered_user_runner::BrokeredUserRunner`] in a single `/bin/sh` invocation.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use tddy_spawn::brokered_user_runner::{BackendUserRunner, BrokeredUserRunner};

use super::{AgentKey, AgentSocketResolver, AgentStatus, SshAgentProbe};

/// Sentinel line prefix naming the selected candidate socket path in brokered probe stdout.
pub const AGENT_SOCKET_SENTINEL: &str = "TDDY_AGENT_SOCKET:";
/// Sentinel line emitted when no candidate socket existed or answered.
pub const AGENT_NONE_SENTINEL: &str = "TDDY_AGENT_NONE";
/// Sentinel line marking the start of `ssh-add -l` key output lines.
pub const AGENT_KEYS_BEGIN: &str = "TDDY_AGENT_KEYS_BEGIN";
/// Sentinel line marking the end of `ssh-add -l` key output lines.
pub const AGENT_KEYS_END: &str = "TDDY_AGENT_KEYS_END";

/// The process-global brokered runner set once by `tddy-daemon` at startup, matching
/// `tddy_cli_sessions::tmux::set_user_runner`.
static USER_RUNNER: OnceLock<BackendUserRunner> = OnceLock::new();

/// Install the daemon's brokered runner for cross-user ssh-agent probes. First call wins.
pub fn set_user_runner(runner: BackendUserRunner) {
    let _ = USER_RUNNER.set(runner);
}

/// The installed brokered runner, when one was configured and supervises this host.
pub(crate) fn brokered_runner() -> Option<&'static BackendUserRunner> {
    USER_RUNNER.get().filter(|runner| runner.is_supervised())
}

/// The five fixed candidate paths under `/run/user/<uid>`, in priority order.
#[must_use]
pub fn well_known_agent_candidates(uid: u32) -> Vec<PathBuf> {
    let runtime_dir = PathBuf::from(format!("/run/user/{uid}"));
    vec![
        runtime_dir.join("ssh-agent.socket"),
        runtime_dir.join("gnupg/S.gpg-agent.ssh"),
        runtime_dir.join("keyring/ssh"),
        runtime_dir.join("gcr/ssh"),
        runtime_dir.join("openssh_agent"),
    ]
}

/// What a brokered ssh-agent probe established about an OS user's runtime directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokeredAgentProbeResult {
    /// Selected live agent socket, or `None` when no candidate socket exists or answers.
    pub socket: Option<PathBuf>,
    /// Identities reported by `ssh-add -l` on `socket` (empty if reachable with no keys or none).
    pub keys: Vec<AgentKey>,
}

/// Build the POSIX `/bin/sh` script that checks `candidates` in priority order as `os_user`:
/// preferring the first candidate holding keys (`ssh-add -l` exit 0), else the first empty
/// reachable candidate (`ssh-add -l` exit 1), else emitting [`AGENT_NONE_SENTINEL`].
#[must_use]
pub fn agent_probe_shell_script(candidates: &[PathBuf]) -> String {
    // TODO(brokered-agent-probe): implement building the POSIX `/bin/sh` loop over `candidates`
    // emitting `AGENT_SOCKET_SENTINEL` + `AGENT_KEYS_BEGIN`..`AGENT_KEYS_END` or `AGENT_NONE_SENTINEL`.
    let _ = candidates;
    String::new()
}

/// Parse the sentinel-framed stdout of [`agent_probe_shell_script`] into a
/// [`BrokeredAgentProbeResult`].
pub fn parse_brokered_agent_probe(stdout: &str) -> Result<BrokeredAgentProbeResult, String> {
    // TODO(brokered-agent-probe): implement parsing `AGENT_NONE_SENTINEL`, `AGENT_SOCKET_SENTINEL`,
    // and `ssh-add -l` lines (`<bits> <SHA256:...> <comment> (<TYPE>)`) between sentinels.
    let _ = stdout;
    Err("brokered ssh-agent probe parser not implemented".to_string())
}

/// Injectable brokered ssh-agent resolver & probe backed by any [`BrokeredUserRunner`].
pub struct BrokeredAgentSockets {
    runner: Arc<dyn BrokeredUserRunner>,
}

impl BrokeredAgentSockets {
    /// Create a brokered agent resolver/probe delegating every lookup to `runner`.
    #[must_use]
    pub fn new(runner: Arc<dyn BrokeredUserRunner>) -> Self {
        Self { runner }
    }

    /// Run the brokered probe for `os_user` and return the selected socket and keys.
    pub fn probe_user(&self, os_user: &str) -> Result<BrokeredAgentProbeResult, String> {
        // TODO(brokered-agent-probe): implement resolving `os_user`'s uid, running
        // `agent_probe_shell_script(&well_known_agent_candidates(uid))` through `self.runner`,
        // and parsing stdout with `parse_brokered_agent_probe`.
        let _ = (&self.runner, os_user);
        Err("brokered ssh-agent probe not implemented".to_string())
    }
}

impl AgentSocketResolver for BrokeredAgentSockets {
    fn socket_for(&self, os_user: &str) -> Result<Option<PathBuf>, String> {
        self.probe_user(os_user).map(|result| result.socket)
    }
}

impl SshAgentProbe for BrokeredAgentSockets {
    fn identities(&self, os_user: &str) -> AgentStatus {
        match self.probe_user(os_user) {
            Ok(BrokeredAgentProbeResult {
                socket: Some(_),
                keys,
            }) => AgentStatus::holding(keys),
            Ok(BrokeredAgentProbeResult { socket: None, .. }) => AgentStatus::unreachable(),
            Err(reason) => AgentStatus::failed(reason),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_brokered_agent_probe_extracts_socket_and_keys_including_spaces_in_comment() {
        // Given sentinel-framed probe output with an openssh_agent socket and an ed25519 identity
        // whose comment contains spaces
        let stdout = format!(
            "{AGENT_SOCKET_SENTINEL}/run/user/1000/openssh_agent\n\
             {AGENT_KEYS_BEGIN}\n\
             256 SHA256:JfISx02kSjWJevGy/MjUdXCv76HaRM3YkYNvepTyHD8 mantas on rpi-5 (ED25519)\n\
             {AGENT_KEYS_END}\n"
        );

        // When parsed
        let parsed = parse_brokered_agent_probe(&stdout).expect("valid probe output parses");

        // Then the socket path and parsed identity are returned intact
        assert_eq!(
            parsed.socket,
            Some(PathBuf::from("/run/user/1000/openssh_agent"))
        );
        assert_eq!(
            parsed.keys,
            vec![AgentKey {
                key_type: "ED25519".to_string(),
                fingerprint: "SHA256:JfISx02kSjWJevGy/MjUdXCv76HaRM3YkYNvepTyHD8".to_string(),
                comment: "mantas on rpi-5".to_string(),
            }]
        );
    }

    #[test]
    fn agent_probe_shell_script_includes_all_five_candidates_in_priority_order() {
        // Given the five well-known candidates for uid 1000
        let candidates = well_known_agent_candidates(1000);

        // When rendering the probe shell script
        let script = agent_probe_shell_script(&candidates);

        // Then every candidate appears in the exact priority order
        let mut last_pos = 0usize;
        for candidate in &candidates {
            let needle = candidate.display().to_string();
            let pos = script
                .find(&needle)
                .unwrap_or_else(|| panic!("script missing candidate `{needle}`: {script}"));
            assert!(
                pos >= last_pos,
                "candidate `{needle}` appeared out of order"
            );
            last_pos = pos;
        }
    }
}
