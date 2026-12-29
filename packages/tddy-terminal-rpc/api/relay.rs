//! What a relay needs to attach a terminal.

use std::path::PathBuf;

/// Everything a relay needs to attach, with the argument parsing already done.
///
/// The four dispatch modes are not an enum because they are not disjoint at the CLI: `--sandbox`,
/// `--model` and `--initial-prompt` describe the session both gRPC start-and-connect and the
/// LiveKit start path create, and `--daemon-url` is read by three of the four. An enum would have
/// to repeat those fields per variant, and `run_pty_relay` would still have to reject the
/// combinations the CLI can express — which it does here, in one place, with a message naming the
/// two flags that conflict.
#[derive(Debug, Clone)]
pub struct PtyRelayConfig {
    /// Working directory for the spawned command in local PTY mode.
    pub dir: PathBuf,
    /// LiveKit server URL. Its presence is what makes the LiveKit modes reachable.
    pub livekit_url: Option<String>,
    pub livekit_api_key: String,
    pub livekit_api_secret: String,
    /// LiveKit room to join; the relay falls back to `tddy-lobby`.
    pub livekit_room: Option<String>,
    /// Local participant identity in the room.
    pub client_identity: String,
    /// Connect-only: the running session's LiveKit identity, `daemon-<instance>-<session>`.
    pub server_identity: Option<String>,
    /// Start-and-connect: the daemon's own LiveKit identity in the common room.
    pub daemon_identity: Option<String>,
    /// Daemon HTTP base URL, used for auth and for the connectrpc terminal calls.
    pub daemon_url: String,
    /// Session token for `StartSession`. When `None`, one is exchanged via stub auth.
    pub session_token: Option<String>,
    /// Project the new session is created in. Mutually exclusive with `session_id`.
    pub project_id: Option<String>,
    pub agent: Option<String>,
    pub model: String,
    pub session_type: String,
    pub initial_prompt: Option<String>,
    pub permission_mode: Option<String>,
    /// Start claude-cli inside darwin Seatbelt (macOS only).
    pub sandbox: bool,
    /// Attach to this already-running session. Mutually exclusive with `project_id`.
    pub session_id: Option<String>,
    /// Command and arguments to run in local PTY mode.
    pub cmd: Vec<String>,
}
