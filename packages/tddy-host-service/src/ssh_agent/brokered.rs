//! Brokered SSH-agent discovery and key listing for cross-user supervised hosts
//! (`#supervised-rpi5 3/5`).
//!
//! On a default supervised install (`DAEMON_USER=tddy` != mapped `os_user=mantas`), `/run/user/<uid>`
//! is `0700` owned by `mantas`. In-process `stat` and `UnixStream::connect` fail with `EACCES`.
//! This module brokers discovery and `ssh-add -l` key listing as `os_user` through
//! [`tddy_spawn::brokered_user_runner::BrokeredUserRunner`] in a single `/bin/sh` invocation.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use tddy_spawn::brokered_user_runner::{
    block_on_run, BackendUserRunner, BrokeredUserRunner, UserRunOutput,
};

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
/// One shell word: single-quoted, with embedded single quotes escaped the POSIX way, so a
/// candidate path is never re-split or expanded by the `/bin/sh` reading the probe script.
fn sh_single_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

#[must_use]
pub fn agent_probe_shell_script(candidates: &[PathBuf]) -> String {
    let mut script = String::from("empty_socket=''\nempty_keys=''\nfor sock in");
    for candidate in candidates {
        script.push(' ');
        script.push_str(&sh_single_quote(&candidate.display().to_string()));
    }
    script.push_str(
        "; do\n\
         if [ -S \"$sock\" ]; then\n\
         out=$(SSH_AUTH_SOCK=\"$sock\" ssh-add -l 2>/dev/null)\n\
         st=$?\n\
         if [ \"$st\" -eq 0 ]; then\n",
    );
    script.push_str(&format!(
        "printf '{AGENT_SOCKET_SENTINEL}%s\\n' \"$sock\"\n\
         printf '{AGENT_KEYS_BEGIN}\\n'\n\
         if [ -n \"$out\" ]; then printf '%s\\n' \"$out\"; fi\n\
         printf '{AGENT_KEYS_END}\\n'\n\
         exit 0\n\
         elif [ \"$st\" -eq 1 ] && [ -z \"$empty_socket\" ]; then\n\
         empty_socket=\"$sock\"\n\
         empty_keys=\"$out\"\n\
         fi\n\
         fi\n\
         done\n\
         if [ -n \"$empty_socket\" ]; then\n\
         printf '{AGENT_SOCKET_SENTINEL}%s\\n' \"$empty_socket\"\n\
         printf '{AGENT_KEYS_BEGIN}\\n'\n\
         if [ -n \"$empty_keys\" ]; then printf '%s\\n' \"$empty_keys\"; fi\n\
         printf '{AGENT_KEYS_END}\\n'\n\
         exit 0\n\
         fi\n\
         printf '{AGENT_NONE_SENTINEL}\\n'\n\
         exit 0\n"
    ));
    script
}

/// Parse the sentinel-framed stdout of [`agent_probe_shell_script`] into a
/// [`BrokeredAgentProbeResult`].
pub fn parse_brokered_agent_probe(stdout: &str) -> Result<BrokeredAgentProbeResult, String> {
    let mut lines = stdout.lines();
    let first = lines
        .next()
        .ok_or_else(|| "the brokered ssh-agent probe printed nothing at all".to_string())?;
    if first == AGENT_NONE_SENTINEL {
        for extra in lines {
            if !extra.trim().is_empty() {
                return Err(format!(
                    "unexpected output after {AGENT_NONE_SENTINEL}: {extra}"
                ));
            }
        }
        return Ok(BrokeredAgentProbeResult {
            socket: None,
            keys: Vec::new(),
        });
    }
    let socket = first
        .strip_prefix(AGENT_SOCKET_SENTINEL)
        .filter(|path| path.starts_with('/'))
        .ok_or_else(|| {
            format!(
                "expected {AGENT_SOCKET_SENTINEL}<absolute path> or {AGENT_NONE_SENTINEL}, got: {first}"
            )
        })?;
    let socket = PathBuf::from(socket);
    if lines.next() != Some(AGENT_KEYS_BEGIN) {
        return Err(format!(
            "expected {AGENT_KEYS_BEGIN} after the socket line, got nothing usable"
        ));
    }
    let mut keys = Vec::new();
    let mut ended = false;
    for line in lines.by_ref() {
        if line == AGENT_KEYS_END {
            ended = true;
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        keys.push(parse_agent_key_line(line)?);
    }
    if !ended {
        return Err(format!("missing {AGENT_KEYS_END} in brokered probe output"));
    }
    for extra in lines {
        if !extra.trim().is_empty() {
            return Err(format!("unexpected output after {AGENT_KEYS_END}: {extra}"));
        }
    }
    Ok(BrokeredAgentProbeResult {
        socket: Some(socket),
        keys,
    })
}

/// One `ssh-add -l` line — `<bits> <SHA256:...> <comment> (<TYPE>)` — as an [`AgentKey`].
///
/// The comment is free text from another user's key file: carried verbatim, never parsed.
fn parse_agent_key_line(line: &str) -> Result<AgentKey, String> {
    let malformed = || format!("malformed ssh-add -l key line: {line}");
    let mut fields = line.splitn(3, ' ');
    let bits = fields.next().unwrap_or("");
    let fingerprint = fields.next().unwrap_or("");
    let comment_and_type = fields.next().ok_or_else(malformed)?;
    if bits.is_empty() || !bits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(malformed());
    }
    if !fingerprint.starts_with("SHA256:") || fingerprint.len() <= "SHA256:".len() {
        return Err(malformed());
    }
    let open = comment_and_type.rfind(" (").ok_or_else(malformed)?;
    let (comment, typed) = comment_and_type.split_at(open);
    let key_type = typed[2..].strip_suffix(')').ok_or_else(malformed)?;
    if key_type.is_empty() || key_type.chars().any(char::is_whitespace) {
        return Err(malformed());
    }
    Ok(AgentKey {
        key_type: key_type.to_string(),
        fingerprint: fingerprint.to_string(),
        comment: comment.trim().to_string(),
    })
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
        brokered_probe_as_user(&*self.runner, os_user)
    }
}

impl AgentSocketResolver for BrokeredAgentSockets {
    fn socket_for(&self, os_user: &str) -> Result<Option<PathBuf>, String> {
        self.probe_user(os_user).map(|result| result.socket)
    }
}

/// Run the probe script as `os_user` through `runner` and parse what it reports.
///
/// A run that cannot happen — an unreachable or refusing supervisor — is an `Err` naming the
/// cause, never a fabricated negative finding. Only the passwd lookup is wrapped (nothing was
/// established about this user's agent); the run's own refusal and a non-zero script exit
/// travel verbatim so the operator sees what actually refused.
pub(crate) fn brokered_probe_as_user(
    runner: &dyn BrokeredUserRunner,
    os_user: &str,
) -> Result<BrokeredAgentProbeResult, String> {
    let uid = tddy_daemon_kernel::privilege_drop::resolve_pty_os_user(os_user)
        .map_err(|reason| format!("could not look for {os_user}'s ssh-agent socket: {reason}"))?
        .uid;
    let script = agent_probe_shell_script(&well_known_agent_candidates(uid));
    let output = run_as_user_blocking(
        runner,
        os_user,
        Path::new("/bin/sh"),
        &["-c".to_string(), script],
    )?;
    if output.status != 0 {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr = stderr.trim();
        if stderr.is_empty() {
            return Err(format!(
                "the brokered ssh-agent probe for {os_user} exited with status {}",
                output.status
            ));
        }
        return Err(format!(
            "the brokered ssh-agent probe for {os_user} exited with status {}: {stderr}",
            output.status
        ));
    }
    let stdout = String::from_utf8(output.stdout).map_err(|e| {
        format!("the brokered ssh-agent probe for {os_user} printed non-UTF-8 output: {e}")
    })?;
    parse_brokered_agent_probe(&stdout)
}

/// Drive the async [`BrokeredUserRunner::run_as_user`] from the synchronous probe path.
///
/// Not every caller is on a blocking thread: `SshAgentProbe::identities` is, but the daemon's
/// key gate resolves the agent socket straight from an RPC handler's task. [`block_on_run`]
/// drives the run safely from either.
fn run_as_user_blocking(
    runner: &dyn BrokeredUserRunner,
    os_user: &str,
    program: &Path,
    args: &[String],
) -> Result<UserRunOutput, String> {
    block_on_run(runner.run_as_user(os_user, program, args))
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

    /// A runner that answers every run, after yielding once so the answer is truly asynchronous,
    /// with probe output naming `socket` and holding no keys.
    struct AnsweringRunner {
        socket: &'static str,
    }

    #[async_trait::async_trait]
    impl BrokeredUserRunner for AnsweringRunner {
        async fn run_as_user(
            &self,
            _os_user: &str,
            _program: &Path,
            _args: &[String],
        ) -> Result<UserRunOutput, String> {
            tokio::task::yield_now().await;
            Ok(UserRunOutput {
                status: 0,
                stdout: format!(
                    "{AGENT_SOCKET_SENTINEL}{}\n{AGENT_KEYS_BEGIN}\n{AGENT_KEYS_END}\n",
                    self.socket
                )
                .into_bytes(),
                stderr: Vec::new(),
            })
        }
    }

    /// The OS user this test process runs as — a name the probe's passwd lookup resolves.
    fn the_current_os_user() -> String {
        std::env::var("USER").expect("USER must be set to run this test")
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_brokered_probe_called_from_an_async_task_on_the_daemons_runtime_answers() {
        // Given a brokered runner, and a caller on a multi-thread runtime's worker — where the
        // daemon's key gate resolves an OS user's agent socket, inside an RPC handler
        let runner = AnsweringRunner {
            socket: "/run/user/1002/ssh-agent.socket",
        };

        // When the probe runs from that async task, without `spawn_blocking`
        let probed = brokered_probe_as_user(&runner, &the_current_os_user());

        // Then it answers with the runner's socket instead of panicking the worker
        assert_eq!(
            probed.expect("the probe answers").socket,
            Some(PathBuf::from("/run/user/1002/ssh-agent.socket"))
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_brokered_probe_called_from_a_current_thread_runtime_answers() {
        // Given a brokered runner, and a caller on a current-thread runtime's only thread
        let runner = AnsweringRunner {
            socket: "/run/user/1002/openssh_agent",
        };

        // When the probe runs from that async task
        let probed = brokered_probe_as_user(&runner, &the_current_os_user());

        // Then it answers instead of panicking or parking the runtime on its own work
        assert_eq!(
            probed.expect("the probe answers").socket,
            Some(PathBuf::from("/run/user/1002/openssh_agent"))
        );
    }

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
