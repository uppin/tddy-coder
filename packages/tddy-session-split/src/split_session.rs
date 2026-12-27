//! Wiring for a **split** session: the agent runs on this daemon, its git worktree lives on another.
//!
//! PRD: `docs/ft/daemon/remote-managed-worktree.md`.
//!
//! There is no repository on this host, so the agent gets a context directory instead of a worktree,
//! an allowlist that leaves it no native filesystem tool, and a `TDDY_REMOTE_*` environment pointing
//! `tddy-tools --mcp` at the *codebase* daemon over LiveKit. Everything here is per-spawn and is
//! rebuilt on resume — notably the join token, which is scoped to a lifetime that may have elapsed.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tddy_core::backend::RemoteToolEnv;
use tddy_daemon_auth::SessionTokens;
use tddy_rpc::Status;

/// Lifetime of the agent's scoped room join token, as the split-room port is asked to issue it.
///
/// Matches the per-session PTY bridge's token (`LiveKitTerminalExposure`): long
/// enough that a working day of tool calls never re-authenticates, short enough that a leaked token
/// expires. It is the lifetime of each token, not of the agent's access: the agent's `tddy-tools
/// --mcp` renews its token before it runs out (`tddy_daemon_auth::SessionTokens::renew_agent`), and
/// a resumed session mints a fresh one.
pub const SPLIT_AGENT_TOKEN_TTL: Duration = tddy_github::AGENT_TOKEN_TTL;

/// Claude's own filesystem and shell tools, hard-disabled for a split session.
///
/// `--allowedTools` alone only removes a tool's pre-approval: the native built-in stays callable
/// through the permission prompt. On this host those tools would operate on the context directory —
/// which is not the codebase — so every one of them is named in `--disallowedTools`, which takes
/// precedence and removes them outright. This is the enforcement the PRD's "claude-cli only"
/// restriction rests on (§ Why claude-cli only).
///
/// The launch itself reads the list off `claude.yaml`'s `host_agent` variant
/// (`CodingAgentSpec::variant_args`); this constant is what the other consumers read, and a test
/// pins the two to each other.
pub const NATIVE_FILESYSTEM_TOOLS: &[&str] = &[
    "Read",
    "Write",
    "Edit",
    "MultiEdit",
    "NotebookEdit",
    "Bash",
    "BashOutput",
    "KillShell",
    "Glob",
    "Grep",
    "LS",
];

/// Everything a split session's agent process needs to reach a worktree on another daemon.
pub struct SplitAgentWiring {
    /// Directory the agent runs in, standing in for the repository it does not have.
    pub context_dir: PathBuf,
    /// `claude` flags: the `mcp__tddy-tools__*` allowlist, the native-tool disallowlist, the
    /// permission-prompt tool, and the MCP config registering `tddy-tools --mcp`.
    pub extra_args: Vec<String>,
    /// The agent process's own environment additions: never a `TDDY_*` variable. The
    /// `TDDY_REMOTE_*` transport and the roster seed are registered on its `tddy-tools --mcp`
    /// server, in `extra_args`' MCP config.
    pub env: Vec<(String, String)>,
    /// The session pointer the agent's context dir holds while it runs ([`split_session_pointer`]):
    /// the same transport, for a `tddy-tools` that finds its session by walking up from its cwd.
    /// Placed by the spawn, removed when the agent exits ([`crate::split_ports::SplitSessionPointers`]).
    pub session_pointer: Option<tddy_core::session_pointer::SessionPointer>,
}

/// The `.tddy/session.json` a split agent's context dir `context_dir` holds: `remote` — the
/// transport to its codebase session (session, instance, room, identity, token) — by variable name,
/// owned by this daemon on this host. It names no toolcall socket: a split session has no workflow
/// listener on this host.
pub fn split_session_pointer(
    remote: &RemoteToolEnv,
    context_dir: &Path,
    session_dir: &Path,
) -> tddy_core::session_pointer::SessionPointer {
    tddy_core::session_pointer::SessionPointer {
        socket: None,
        repo_dir: context_dir.to_path_buf(),
        session_dir: Some(session_dir.to_path_buf()),
        remote: remote.env_pairs().into_iter().collect(),
        notify: Default::default(),
        owner: Some(tddy_core::session_pointer::SessionPointerOwner::this_process()),
    }
}

/// Identity prefix reserved for split sessions' agent participants.
///
/// Derived in [`tddy_daemon_kernel::daemon_identity`] rather than here because the module that
/// *refuses* a participant carrying it — `livekit_peer_discovery` — now lives in
/// `tddy-daemon-livekit`, while the one that *mints* it is this one. Re-exported so every caller's
/// path is unchanged, and so there stays exactly one definition.
pub use tddy_daemon_kernel::daemon_identity::SPLIT_AGENT_IDENTITY_PREFIX;

/// The LiveKit participant identity a split session's agent joins the common room under.
///
/// Session-scoped and distinct from both daemon identities (`daemon-…`) and the bare instance ids
/// the discovery participants use, so the token grants exactly one agent's presence and an operator
/// reading the room roster can tell whose it is.
pub fn split_agent_participant_identity(session_id: &str) -> String {
    format!("{SPLIT_AGENT_IDENTITY_PREFIX}{session_id}")
}

// The mirror of `split_pairing`, read on the `workspace` half, lives in `tddy_core` beside the
// `tddy_core::SessionMetadata` fields it reads — `tddy_core::paired_agent`, which both callers
// (`connection_service::agent_roster`, `tddy_session_files::context_files`) name directly. It
// moved because a session-file reader calling back into `split_session` made the two mutually
// dependent; there is deliberately no re-export here, because a facade nothing goes through is a
// second path to one definition rather than a shorter one.

/// Where a split session's context directory lives: inside the session directory, so it is removed
/// with the session and needs no separate lifetime.
pub fn split_context_dir(session_dir: &Path) -> PathBuf {
    session_dir.join("context")
}

/// Build the agent's working directory, populated from the repository it stands in for.
///
/// The agent has no repository here, so the directory carries the managed-codebase preamble telling
/// it the codebase is elsewhere and reachable only through `mcp__tddy-tools__*` — and, beneath that,
/// the project's own guidance: everything `globs` names, fetched from `source`. Unlike the sandboxed
/// context dir, it is not made read-only: there the jail mounts it read-only, while here what keeps
/// the agent out of it is the tool disallowlist, and `claude` still needs a writable cwd.
///
/// `withdrawals` names each roster agent beside the tools it took over, so the preamble says where a
/// withdrawn tool went. Without it the main agent is left to discover mid-turn that a tool it can
/// see is refused, with nothing telling it which agent to ask instead. An empty slice renders the
/// plain notice, byte for byte — the ordinary split session, which has no agents.
///
/// **A fetch that fails fails the build.** No partial context dir, no notice-only directory, no
/// fallback: `StartSession` fails and the caller tears down the worktree it created on the codebase
/// daemon. A split session that cannot read its project's rules must not start pretending it has,
/// because nothing downstream could tell the difference — this is
/// [`crate::connection_service`]'s rule for `split_roster_from_codebase_host`, applied to the
/// guidance for the same reason it applies to the roster.
pub fn build_split_context_dir(
    spec: &tddy_coding_agent_specs::CodingAgentSpec,
    session_dir: &Path,
    withdrawals: &[(String, Vec<String>)],
    globs: &[&str],
    source: &dyn tddy_session_files::context_sync::ContextSource,
) -> Result<PathBuf, Status> {
    build_split_context_dir_on(
        &tddy_fs::DiskFs,
        spec,
        session_dir,
        withdrawals,
        globs,
        source,
    )
}

/// [`build_split_context_dir`] through the filesystem port.
pub fn build_split_context_dir_on(
    fs: &dyn tddy_fs::Fs,
    spec: &tddy_coding_agent_specs::CodingAgentSpec,
    session_dir: &Path,
    withdrawals: &[(String, Vec<String>)],
    globs: &[&str],
    source: &dyn tddy_session_files::context_sync::ContextSource,
) -> Result<PathBuf, Status> {
    let context_dir = split_context_dir(session_dir);
    fs.create_dir_all(&context_dir)
        .map_err(|e| Status::internal(format!("failed to create split context dir: {e}")))?;
    let borrowed = agent_argv::borrowed_withdrawals(withdrawals);
    let replacements = agent_argv::subagent_replacements(withdrawals, &borrowed);

    // The guidance files the preamble leads are the split agent's spec's `instructions.files`.
    let guidance_files = spec.agent.instructions.files.clone();
    let preamble = tddy_sandbox::managed_codebase_preamble(&replacements, &guidance_files);
    let glob_strings: Vec<String> = globs.iter().map(ToString::to_string).collect();
    tddy_session_files::context_sync::ContextSyncer::populate(
        &tddy_fs::DiskFs,
        &context_dir,
        &preamble,
        &glob_strings,
        &guidance_files,
        source,
    )?;

    // Written last and unconditionally, because a repository with no `CLAUDE.md` still has to leave
    // the agent something saying where its codebase is. `prepend_preamble` is a no-op on a file the
    // populate step already led with the preamble, so this neither doubles the notice nor discards
    // the project's text.
    for filename in &guidance_files {
        let path = context_dir.join(filename);
        let body = match fs.read_to_string(&path) {
            Ok(body) => body,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                return Err(Status::internal(format!(
                    "failed to read split context {}: {e}",
                    filename.display()
                )))
            }
        };
        fs.write(
            &path,
            tddy_sandbox::prepend_preamble(&preamble, &body).as_bytes(),
        )
        .map_err(|e| {
            Status::internal(format!(
                "failed to write split context {}: {e}",
                filename.display()
            ))
        })?;
    }
    Ok(context_dir)
}

pub use crate::{agent_argv, agent_credentials};
pub use agent_argv::*;

pub use agent_credentials::*;

/// The split agent's tool environment from the room join the split-room port issued: it reaches the
/// codebase daemon's session through that room, as `host_identity`'s peer, carrying
/// `agent_session_token`.
///
/// `codebase_session_id` is the **workspace session on the codebase daemon**, not this session:
/// that daemon resolves the worktree from its own sessions base keyed by the id it is given, so the
/// agent's own id would find nothing there.
///
/// The join's token grants room-join under one pinned identity for one room, and it is all of the
/// room's credentials the agent is given: whatever minted it — and could mint a token for any room
/// as any identity — stays with the port, out of reach of an agent running model-authored code.
///
/// The RPC server the agent addresses is `host_identity`, the room's host: only the daemon that
/// hosts a room is in it, so the identity and the room have to travel together.
/// `codebase_instance_id` is not that identity — it hosts no room and joins none — it is the
/// forwarding hint the room's host routes on to reach the checkout.
pub fn split_remote_tool_env_from_join(
    join: &tddy_daemon_extensions::SplitAgentJoin,
    host_identity: &str,
    agent_session_token: String,
    target: &SplitSpawnTarget<'_>,
) -> RemoteToolEnv {
    RemoteToolEnv {
        // A split session has no HTTP route to its worktree: this daemon's own URL would answer,
        // but from the wrong host's filesystem. Left empty so the room transport is the only one
        // configured rather than a wrong one waiting behind it.
        daemon_url: String::new(),
        daemon_socket: None,
        session_id: target.codebase_session_id.to_string(),
        session_token: agent_session_token,
        daemon_instance_id: Some(target.codebase_instance_id.to_string()),
        livekit_url: Some(join.url.clone()),
        livekit_room: Some(join.room.clone()),
        server_identity: Some(host_identity.to_string()),
        livekit_token: Some(join.token.clone()),
    }
}

/// Mint the agent's own session token and build the `TDDY_REMOTE_*` environment around the room
/// join `room` carries (see [`split_remote_tool_env_from_join`]).
///
/// `target.session_token` is the *caller's* credential and is never forwarded: it is proof of who
/// asked, and the agent gets one of its own minted from it with `tokens` (see
/// [`mint_agent_session_token`]).
pub fn split_remote_tool_env(
    room: &SplitAgentRoom,
    tokens: &SessionTokens,
    target: &SplitSpawnTarget<'_>,
) -> Result<RemoteToolEnv, Status> {
    let agent_session_token = agent_credentials::mint_agent_session_token(
        tokens,
        target.session_token,
        target.session_id,
    )?;
    Ok(split_remote_tool_env_from_join(
        &room.join,
        &room.host_identity,
        agent_session_token,
        target,
    ))
}

/// Build the `TDDY_REMOTE_*` environment for a **sandboxed codebase** agent — the placement whose
/// jailed checkout is held by this very daemon.
///
/// The sibling of [`split_remote_tool_env`], with its central reasoning inverted. There, this
/// daemon's own URL is deliberately left empty because it would answer from the wrong host's
/// filesystem; here it is exactly the right route, because the workspace session holding the
/// jailed checkout is one this daemon serves. So the HTTP transport is the only one configured,
/// and **every LiveKit field is left unset**: the placement has no peer hop, so it needs no common
/// room, no peer discovery and no join token, and a half-configured transport is how a daemon that
/// has never joined a room would start failing to serve it.
///
/// `checkout_session_id` is the **workspace session** holding the worktree, not the agent's own —
/// the same rule the split path follows, and here it is decisive twice over: the agent's own id
/// resolves to a session with no worktree, and one `exec_tool_route` answers `HostWorktree` for,
/// running every tool call outside the jail.
///
/// `agent_session_token` is minted for the agent (see [`mint_agent_session_token`]); the caller's
/// own credential is proof of who asked and is never forwarded.
pub fn colocated_jail_tool_env(
    this_daemon_url: &str,
    checkout_session_id: &str,
    agent_session_token: &str,
    daemon_socket: Option<String>,
) -> RemoteToolEnv {
    RemoteToolEnv {
        daemon_url: this_daemon_url.to_string(),
        // Set when this daemon serves no HTTP listener (an embedded host). The agent prefers it
        // over `daemon_url`, which on such a host is only where a GitHub sign-in returns — every
        // tool call POSTed there came back `relay parse error` from an empty 404 body.
        daemon_socket,
        session_id: checkout_session_id.to_string(),
        session_token: agent_session_token.to_string(),
        // No peer to forward to: `daemon_instance_id` is the hop a split takes to reach another
        // host, and both halves of this placement are here.
        daemon_instance_id: None,
        livekit_url: None,
        livekit_room: None,
        server_identity: None,
        livekit_token: None,
    }
}

/// The room a split session's agent joins, as the split-room port issued it.
pub struct SplitAgentRoom {
    /// The room, its URL, and the agent's join token for it.
    pub join: tddy_daemon_extensions::SplitAgentJoin,
    /// The participant identity serving RPC in the join's room — the facilitating daemon's, since
    /// that is the daemon that opens the room and the only one that joins it. Carried beside the
    /// join so an agent can never be pointed at a participant that is not in the room it was given.
    pub host_identity: String,
}

impl SplitAgentRoom {
    /// Ask `split_rooms` for the join of `session_id`'s own room, refusing a split placement the
    /// agent could not be wired for — a daemon with no room integration refuses it here.
    ///
    /// The room is this session's, hosted by this daemon — the one running the agent, and therefore
    /// the session's facilitating daemon. Named from `session_id`, never from the codebase daemon's
    /// session: that daemon hosts no room, so a room named after its session would be one nobody is
    /// in. The agent belongs in the room of the worktree it was given, so its join admits it there
    /// and nowhere else — not to the lobby every daemon and browser in the project shares. Start
    /// and resume derive it the same way, so a resumed agent rejoins the room it left.
    ///
    /// Called by a split start before the codebase daemon is asked to create anything: a wiring
    /// failure discovered afterwards would strand a worktree on a host the operator may never look
    /// at.
    pub fn issued_by(
        split_rooms: &dyn tddy_daemon_extensions::SplitRoomHosting,
        config: &tddy_daemon_kernel::config::DaemonConfig,
        session_id: &str,
    ) -> Result<Self, Status> {
        let join = split_rooms.agent_join(
            &tddy_daemon_kernel::peer_forwarding::session_room_name(session_id),
            &split_agent_participant_identity(session_id),
            SPLIT_AGENT_TOKEN_TTL,
        )?;
        Ok(Self {
            join,
            host_identity: tddy_daemon_kernel::peer_forwarding::daemon_rpc_identity(
                &tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(config),
            ),
        })
    }
}

/// Which session is being spawned, and the checkout on a peer it is paired with.
///
/// Grouped rather than passed loose because all four are `&str` and three of them are ids: the
/// session's own, the peer's, and the session's on that peer. Positional arguments of one type are
/// exactly what a rename or an inserted parameter silently transposes, and transposing these two
/// session ids wires an agent to the wrong checkout — which the caller cannot see, because the
/// wiring it gets back looks the same either way.
pub struct SplitSpawnTarget<'a> {
    /// The split session's own id, on the daemon running the agent.
    pub session_id: &'a str,
    /// The peer holding the codebase, worktree and roster.
    pub codebase_instance_id: &'a str,
    /// This session's id *on that peer* — the `workspace` session that owns the worktree.
    pub codebase_session_id: &'a str,
    /// The caller's credential, from which the agent's own is minted. Never forwarded as-is.
    pub session_token: &'a str,
}

/// Assemble everything the agent spawn needs, with a fresh join from `split_rooms`.
///
/// `withdrawals` is the session's roster as [`wire_roster_withdrawals`] renders it — read from the
/// codebase daemon, since that is the host that holds it. It reaches both halves of the spawn: the
/// context dir's appendix names the agent each tool went to, and Claude's own tool flags stop
/// pre-approving the tools the roster took away.
/// `globs` and `source` are the session backend's allow-list and the repository it is read from —
/// the codebase daemon on a resume, reached through a fetch already completed by the caller. A fetch
/// that failed has already failed this call, for the reason [`build_split_context_dir`] gives.
/// `spec` is the split agent as the host's registry holds it ([`agent_argv::split_agent_spec`]);
/// `roster_seed` is [`roster_seed_env_pairs`] of the roster `withdrawals` was read from, for the
/// agent's `tddy-tools` alone.
#[allow(clippy::too_many_arguments)]
pub fn prepare_split_agent_wiring(
    spec: &tddy_coding_agent_specs::CodingAgentSpec,
    split_rooms: &dyn tddy_daemon_extensions::SplitRoomHosting,
    config: &tddy_daemon_kernel::config::DaemonConfig,
    tokens: &SessionTokens,
    session_dir: &Path,
    tddy_tools_path: &str,
    target: &SplitSpawnTarget<'_>,
    withdrawals: &[(String, Vec<String>)],
    roster_seed: &[(String, String)],
    globs: &[&str],
    source: &dyn tddy_session_files::context_sync::ContextSource,
) -> Result<SplitAgentWiring, Status> {
    let room = SplitAgentRoom::issued_by(split_rooms, config, target.session_id)?;
    let remote = split_remote_tool_env(&room, tokens, target)?;
    let tool_server_env: Vec<(String, String)> = remote
        .env_pairs()
        .into_iter()
        .chain(roster_seed.iter().cloned())
        .collect();
    let context_dir = build_split_context_dir(spec, session_dir, withdrawals, globs, source)?;
    let session_pointer = Some(split_session_pointer(&remote, &context_dir, session_dir));
    Ok(SplitAgentWiring {
        context_dir,
        extra_args: agent_argv::split_claude_extra_args(
            spec,
            session_dir,
            tddy_tools_path,
            &tool_server_env,
            withdrawals,
        )?,
        env: spec
            .run
            .env
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect(),
        session_pointer,
    })
}

/// Daemon that opens `ssh(1)` for this session's exec catalog: the code-managing host.
///
/// Co-located: the session host is the OpenSSH client. Split: the codebase host holds the
/// checkout and is the client — the agent host has no worktree and must not open SSH.
/// `tddy-tools` in the jail never sees ssh-agent; dispatch stays IPC/HTTP/LiveKit to this daemon.
pub fn ssh_client_daemon_instance_id(
    session_host_daemon_id: &str,
    codebase_host_daemon_id: &str,
) -> String {
    if !codebase_host_daemon_id.is_empty() && codebase_host_daemon_id != session_host_daemon_id {
        return codebase_host_daemon_id.to_string();
    }
    session_host_daemon_id.to_string()
}

#[cfg(test)]
mod ssh_client_tests {
    use super::ssh_client_daemon_instance_id;

    #[test]
    fn a_colocated_sessions_ssh_client_is_the_session_host() {
        // Given the checkout lives on the same daemon as the agent
        // When
        let ssh_client = ssh_client_daemon_instance_id("laptop-a", "laptop-a");

        // Then that host's ~/.ssh/config is what the dropdown lists, and it opens ssh(1)
        assert_eq!(ssh_client, "laptop-a");
    }

    #[test]
    fn an_empty_codebase_host_means_the_session_host_opens_ssh() {
        // Given co-located placement spelled as "same as host"
        // When
        let ssh_client = ssh_client_daemon_instance_id("laptop-a", "");

        // Then
        assert_eq!(ssh_client, "laptop-a");
    }

    #[test]
    fn a_split_sessions_ssh_client_is_the_codebase_host_not_the_agent_host() {
        // Given a split: agent on laptop-a, checkout on workstation-b
        // When
        let ssh_client = ssh_client_daemon_instance_id("laptop-a", "workstation-b");

        // Then A does not SSH — it has no checkout. B opens ssh(1) (and n2's RemoteShell on B
        // is what a split Read uses; that behaviour is sequenced on exec green).
        assert_eq!(ssh_client, "workstation-b");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::Arc;
    use std::time::SystemTime;

    use tddy_daemon_auth::{DaemonSigningKey, StandaloneKeyDirectory, SIGNING_KEY_FILE};
    use tddy_github::{
        GitHubUser, SessionClaims, SessionTokenVerifier, TokenPrincipal, SESSION_TOKEN_TTL,
    };

    /// The session room as the facilitating daemon's split-room port issued it: the agent's join,
    /// and the identity that daemon serves RPC on inside the room. The two travel together because
    /// only the daemon that hosts a room can say who is in it.
    fn a_room_hosted_by(host_instance_id: &str) -> SplitAgentRoom {
        SplitAgentRoom {
            join: tddy_daemon_extensions::SplitAgentJoin {
                room: "session-agent-side-session".to_string(),
                url: "ws://livekit.invalid:7880".to_string(),
                token: "a-join-scoped-to-the-session-room".to_string(),
            },
            host_identity: format!("daemon-{host_instance_id}"),
        }
    }

    fn a_room() -> SplitAgentRoom {
        a_room_hosted_by("workstation-a")
    }

    fn env_value(env: &RemoteToolEnv, key: &str) -> Option<String> {
        env.env_pairs()
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    /// The daemon running the agent — the one the operator signed in on — with a signing identity
    /// of its own. The codebase daemon learns its public key from the common room; that key, and
    /// no shared secret, is what makes a token minted here verifiable over there.
    struct AnAgentHost {
        key: DaemonSigningKey,
        tokens: SessionTokens,
        _home: tempfile::TempDir,
    }

    fn an_agent_host() -> AnAgentHost {
        let home = tempfile::tempdir().unwrap();
        let key = DaemonSigningKey::load_or_generate_on(
            &tddy_fs::DiskFs,
            &home.path().join(SIGNING_KEY_FILE),
        )
        .expect("the agent host generates its keypair");
        let tokens = SessionTokens::new(&key, Arc::new(StandaloneKeyDirectory));
        AnAgentHost {
            key,
            tokens,
            _home: home,
        }
    }

    /// The operator who pressed *start* in the browser. Their GitHub login is what the codebase
    /// daemon looks up in its own `users[]` table to decide which OS user the tools run as.
    fn a_signed_in_operator() -> GitHubUser {
        GitHubUser {
            id: 22_573_333,
            login: "uppin".to_string(),
            avatar_url: "https://avatars.githubusercontent.com/u/22573333?v=4".to_string(),
            name: "Mantas Indrasius".to_string(),
        }
    }

    /// The credential the web caller presents on `StartSession`, with `seconds` of life left on it.
    ///
    /// The browser holds a refresh token and re-mints this well before expiry; a spawned agent
    /// holds neither, so whatever is left here is all it would ever get.
    impl AnAgentHost {
        fn a_caller_token_with_seconds_left(&self, seconds: u64) -> String {
            self.tokens
                .signer()
                .mint(&a_signed_in_operator(), Duration::from_secs(seconds))
        }

        /// A caller token as freshly minted as one ever is — the full five minutes.
        fn a_caller_token(&self) -> String {
            self.a_caller_token_with_seconds_left(SESSION_TOKEN_TTL.as_secs())
        }

        /// A caller token whose five minutes ran out ten minutes ago.
        fn an_expired_caller_token(&self) -> String {
            self.tokens.signer().mint_with_issued_at(
                &a_signed_in_operator(),
                SystemTime::now() - Duration::from_secs(900),
                SESSION_TOKEN_TTL,
            )
        }

        /// The long-lived credential the browser keeps to mint access tokens with. Never a valid
        /// RPC credential, so never a valid thing to wire a session's whole toolchain on.
        fn a_caller_refresh_token(&self) -> String {
            self.tokens.signer().mint_refresh(&a_signed_in_operator())
        }

        fn split_env_for_caller(&self, caller_token: &str) -> Result<RemoteToolEnv, Status> {
            split_remote_tool_env(
                &a_room(),
                &self.tokens,
                &SplitSpawnTarget {
                    session_id: "agent-side-session",
                    codebase_instance_id: "workstation-b",
                    codebase_session_id: "codebase-side-session",
                    session_token: caller_token,
                },
            )
        }

        /// The claims a codebase daemon that learned this host's public key would read off the
        /// agent's token.
        fn claims_the_codebase_daemon_would_read(&self, token: &str) -> SessionClaims {
            SessionTokenVerifier::verify(token, &self.key.verifying_key(), SystemTime::now())
                .expect("the agent's token must verify under the agent host's published key")
        }
    }

    fn the_agents_session_token(env: &RemoteToolEnv) -> String {
        env_value(env, "TDDY_REMOTE_SESSION_TOKEN")
            .expect("the agent must be given a session token")
    }

    struct WiringRefusal(Status);

    fn assert_wiring_refused(result: Result<RemoteToolEnv, Status>) -> WiringRefusal {
        match result {
            Err(status) => WiringRefusal(status),
            Ok(_) => {
                panic!("expected the split wiring to be refused, but it produced an environment")
            }
        }
    }

    impl WiringRefusal {
        fn has_message_containing(self, fragment: &str) -> Self {
            let message = self.0.message().to_string();
            assert!(
                message.contains(fragment),
                "expected the refusal to mention '{fragment}'; got '{message}'"
            );
            self
        }
    }

    #[test]
    fn the_agents_session_token_outlives_the_callers_five_minute_access_token() {
        // Given a caller whose access token has 88 seconds left on it — the browser refreshes its
        // own well before expiry, but a spawned agent has no refresh token and no way to ask
        let host = an_agent_host();
        let caller_token = host.a_caller_token_with_seconds_left(88);

        // When
        let env = host
            .split_env_for_caller(&caller_token)
            .expect("mint split env");

        // Then the agent is given a credential of its own, with the same life as the LiveKit join
        // token minted beside it. Copying the caller's instead leaves every remote tool call
        // failing UNAUTHENTICATED on the codebase daemon 88 seconds into the session.
        let claims = host.claims_the_codebase_daemon_would_read(&the_agents_session_token(&env));
        assert_eq!(claims.exp - claims.iat, SPLIT_AGENT_TOKEN_TTL.as_secs());
    }

    #[test]
    fn the_agent_gets_a_credential_of_its_own_under_the_callers_identity() {
        // Given
        let host = an_agent_host();
        let caller_token = host.a_caller_token();

        // When
        let env = host
            .split_env_for_caller(&caller_token)
            .expect("mint split env");

        // Then the agent holds a token that is not the caller's — the caller's is refreshed in the
        // browser and dies in the agent's environment — minted under the same GitHub login, which
        // is what the codebase daemon looks up in its own `users[]` table to pick an OS user.
        let agent_token = the_agents_session_token(&env);
        assert_ne!(agent_token, caller_token);
        assert_eq!(
            host.claims_the_codebase_daemon_would_read(&agent_token)
                .login,
            "uppin"
        );
    }

    #[test]
    fn the_agents_session_token_carries_the_agent_principal_and_the_callers_does_not() {
        // Given a signed-in operator's own access token
        let host = an_agent_host();
        let caller_token = host.a_caller_token();

        // When the agent's credential is minted from it
        let env = host
            .split_env_for_caller(&caller_token)
            .expect("mint split env");

        // Then the agent's says it is the agent, which is how a daemon tells the main agent's call
        // from the operator's own, and the operator's says nothing of the kind
        assert_eq!(
            (
                host.claims_the_codebase_daemon_would_read(&caller_token)
                    .principal,
                host.claims_the_codebase_daemon_would_read(&the_agents_session_token(&env))
                    .principal
            ),
            (None, Some(TokenPrincipal::Agent))
        );
    }

    #[test]
    fn wiring_is_refused_when_the_callers_token_has_already_expired() {
        // Given
        let host = an_agent_host();

        // When
        let result = host.split_env_for_caller(&host.an_expired_caller_token());

        // Then — minting a session-length credential from an identity nobody proved would let an
        // expired login start a fully-privileged session on another host
        assert_wiring_refused(result).has_message_containing("expired");
    }

    #[test]
    fn wiring_is_refused_when_the_caller_presents_a_refresh_token() {
        // Given
        let host = an_agent_host();

        // When
        let result = host.split_env_for_caller(&host.a_caller_refresh_token());

        // Then — a refresh token only mints access tokens and never authenticates an RPC.
        // Accepting one here would let the credential the browser keeps at rest authorize a
        // session's entire toolchain on the codebase host.
        assert_wiring_refused(result).has_message_containing("refresh");
    }

    #[test]
    fn wiring_is_refused_when_the_callers_token_names_a_key_nobody_published() {
        // Given a caller token signed by a daemon this one has never heard of
        let host = an_agent_host();
        let stranger = an_agent_host();
        let foreign_token = stranger.a_caller_token();

        // When
        let result = host.split_env_for_caller(&foreign_token);

        // Then — minting under an identity this daemon cannot verify would be it choosing an OS
        // user on the codebase host for somebody it knows nothing about
        assert_wiring_refused(result).has_message_containing(stranger.key.key_id().as_str());
    }

    #[test]
    fn the_agent_is_pointed_at_the_codebase_hosts_session_not_its_own() {
        let host = an_agent_host();
        // When
        let env = split_remote_tool_env(
            &a_room(),
            &host.tokens,
            &SplitSpawnTarget {
                session_id: "agent-side-session",
                codebase_instance_id: "workstation-b",
                codebase_session_id: "codebase-side-session",
                session_token: &host.a_caller_token(),
            },
        )
        .expect("mint split env");

        // Then — the codebase daemon resolves the worktree from its own sessions base by this id, so
        // the agent's own session id would resolve to nothing there
        assert_eq!(
            env_value(&env, "TDDY_REMOTE_SESSION_ID").as_deref(),
            Some("codebase-side-session")
        );
    }

    #[test]
    fn the_agent_addresses_the_daemon_that_hosts_the_room_it_joins() {
        let host = an_agent_host();
        // Given the room this session's facilitating daemon opened and serves RPC in
        let room = a_room_hosted_by("workstation-a");

        // When the agent is wired for a checkout that lives on a different daemon entirely
        let env = split_remote_tool_env(
            &room,
            &host.tokens,
            &SplitSpawnTarget {
                session_id: "agent-side-session",
                codebase_instance_id: "workstation-b",
                codebase_session_id: "codebase-side-session",
                session_token: &host.a_caller_token(),
            },
        )
        .expect("mint split env");

        // Then it addresses the daemon that is in that room. The codebase daemon hosts no room and
        // joins none, so naming it here leaves the agent calling a participant that never arrives:
        // every tool call waits out its timeout instead of reading a file.
        assert_eq!(
            env_value(&env, "TDDY_REMOTE_SERVER_IDENTITY").as_deref(),
            Some("daemon-workstation-a")
        );
    }

    #[test]
    fn the_codebase_daemon_is_named_as_the_forwarding_destination_not_as_the_rpc_server() {
        let host = an_agent_host();
        // Given the same room, hosted by the daemon running the agent
        let room = a_room_hosted_by("workstation-a");

        // When the agent is wired for a checkout on `workstation-b`
        let env = split_remote_tool_env(
            &room,
            &host.tokens,
            &SplitSpawnTarget {
                session_id: "agent-side-session",
                codebase_instance_id: "workstation-b",
                codebase_session_id: "codebase-side-session",
                session_token: &host.a_caller_token(),
            },
        )
        .expect("mint split env");

        // Then the codebase host is still named — as the hop the facilitating daemon forwards to.
        // Addressing the room's host is only half of the route: the daemon that answers there holds
        // no checkout, and `ExecuteTool` routes on this id to reach the one that does.
        assert_eq!(
            env_value(&env, "TDDY_REMOTE_DAEMON_INSTANCE_ID").as_deref(),
            Some("workstation-b")
        );
    }

    #[test]
    fn every_native_filesystem_tool_is_hard_disabled() {
        // Given
        let tmp = tempfile::tempdir().unwrap();

        // When
        let args = split_args_with_no_agents(tmp.path());

        // Then — dropping a tool from --allowedTools only un-pre-approves it; --disallowedTools is
        // what makes a native Read or Bash impossible rather than merely discouraged
        let disallowed: Vec<&str> = args
            .windows(2)
            .filter(|w| w[0] == "--disallowedTools")
            .map(|w| w[1].as_str())
            .collect();
        for tool in ["Read", "Write", "Bash", "Grep", "Glob"] {
            assert!(
                disallowed.contains(&tool),
                "native {tool} must be disallowed; got {disallowed:?}"
            );
        }
        // And the proxied forms stay reachable — they are the only way to the codebase
        let allowed: Vec<&str> = args
            .windows(2)
            .filter(|w| w[0] == "--allowedTools")
            .map(|w| w[1].as_str())
            .collect();
        assert!(
            allowed.contains(&"mcp__tddy-tools__Read"),
            "the proxied Read must remain allowed; got {allowed:?}"
        );
    }

    #[test]
    fn no_mcp_server_but_tddy_tools_is_loaded_for_the_agent() {
        // Given
        let tmp = tempfile::tempdir().unwrap();

        // When
        let args = split_args_with_no_agents(tmp.path());

        // Then — without this, Claude Code merges the user-scoped MCP configuration on top of ours,
        // and a filesystem or shell server configured there would run beside tddy-tools, outside
        // the disallowlist above: the restriction the split placement rests on would be advice
        assert!(
            args.iter().any(|a| a == "--strict-mcp-config"),
            "the MCP config must be the only one loaded; got {args:?}"
        );
    }

    /// Exec tools whose name is *not* also a Claude Code built-in, so [`NATIVE_FILESYSTEM_TOOLS`]
    /// has nothing to disallow for them: they are reachable only in their `mcp__tddy-tools__` form,
    /// which is the form a split session wants.
    ///
    /// Listed rather than inferred so that a **new** exec tool fails the test below until someone
    /// decides which side of the line it falls on. That decision is the whole point: an exec tool
    /// that shares a name with a Claude built-in (as `Read` and `Grep` do) needs the built-in hard
    /// disabled, or the agent gets this host's filesystem instead of the codebase host's.
    const EXEC_TOOLS_WITH_NO_CLAUDE_BUILT_IN: &[&str] = &[
        "StrReplace",
        "Delete",
        "Shell",
        "Await",
        "ReadLints",
        "SemanticSearch",
    ];

    /// The native tools `claude.yaml`'s `host_agent` variant withdraws: what a split session
    /// hard-disables.
    fn native_filesystem_tools() -> Vec<String> {
        the_builtin_split_agent()
            .agent
            .variants
            .remove(tddy_coding_agent_specs::HOST_AGENT_VARIANT)
            .expect("claude declares a host_agent variant")
            .withdraw_native
    }

    #[test]
    fn the_native_filesystem_tools_are_exactly_what_the_host_agent_variant_withdraws() {
        // Then — the launch renders the variant, the other consumers read the constant: one list
        assert_eq!(NATIVE_FILESYSTEM_TOOLS.to_vec(), native_filesystem_tools());
    }

    /// The native Claude built-ins `tddy-sandbox-recipes` knows an exec tool by, other than the
    /// exec tool's own name: `Bash`/`BashOutput`/`KillShell` for `Shell`, `Edit`/`MultiEdit`/
    /// `NotebookEdit` for `Write`. Read out of the public disallowlist builder, which is where that
    /// knowledge lives, so this test tracks it rather than restating it.
    fn native_aliases_the_sandbox_recipes_know() -> Vec<String> {
        let exec_tools = tddy_coding_agent_specs::claude_tools::workspace_exec_tool_names();
        tddy_coding_agent_specs::claude_tools::build_claude_disallowlist(exec_tools)
            .into_iter()
            // The `mcp__tddy-tools__` forms are the proxied tools themselves — the split session's
            // only route to the codebase, and the one thing it must *not* disallow.
            .filter(|tool| !tool.starts_with("mcp__"))
            .filter(|tool| !exec_tools.contains(&tool.as_str()))
            .collect()
    }

    #[test]
    fn the_split_disallowlist_covers_every_native_alias_the_sandbox_recipes_know() {
        // Given the aliases the sandbox path hard-disables when it replaces a tool
        let aliases = native_aliases_the_sandbox_recipes_know();
        assert!(
            !aliases.is_empty(),
            "the sandbox recipes must still expose native aliases, or this test proves nothing"
        );

        // Then — the two lists answer the same question about Claude's own tool inventory, from two
        // crates. A built-in added upstream to one and not the other would silently leave a split
        // agent a native route to *this* host's filesystem, which is the one thing the placement
        // forbids and the only thing enforcing it.
        for alias in &aliases {
            assert!(
                NATIVE_FILESYSTEM_TOOLS.contains(&alias.as_str()),
                "native {alias} is hard-disabled by the sandbox recipes but not by a split session; add it to NATIVE_FILESYSTEM_TOOLS and claude.yaml's host_agent variant"
            );
        }
    }

    #[test]
    fn every_exec_tool_sharing_its_name_with_a_claude_built_in_is_hard_disabled() {
        for tool in tddy_coding_agent_specs::claude_tools::workspace_exec_tool_names() {
            if EXEC_TOOLS_WITH_NO_CLAUDE_BUILT_IN.contains(tool) {
                continue;
            }
            // Then — the proxied `mcp__tddy-tools__Read` stays allowed, but Claude's own `Read`
            // would open a file on the agent host, where the repository does not exist
            assert!(
                NATIVE_FILESYSTEM_TOOLS.contains(tool),
                "exec tool {tool} names a Claude built-in that a split session leaves reachable; \
                 add it to NATIVE_FILESYSTEM_TOOLS and claude.yaml's host_agent variant, or to EXEC_TOOLS_WITH_NO_CLAUDE_BUILT_IN if \
                 Claude has no tool by that name"
            );
        }
    }

    #[test]
    fn the_agents_tool_server_logs_to_a_file_under_the_session_dir() {
        // Given
        let tmp = tempfile::tempdir().unwrap();

        // When
        let args = split_args_with_no_agents(tmp.path());

        // Then — every remote tool call's failures (room connect, peer absent, truncated stream)
        // are reported by tddy-tools, and Claude Code captures an MCP server's stderr: without a
        // log file a split session whose dispatch is failing leaves no evidence on either daemon
        let config_path = args
            .windows(2)
            .find(|w| w[0] == "--mcp-config")
            .map(|w| w[1].clone())
            .expect("an --mcp-config path");
        let config: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(config_path).expect("read MCP config"))
                .expect("MCP config must be JSON");
        let env = &config["mcpServers"]["tddy-tools"]["env"];
        assert_eq!(
            env["TDDY_TOOLS_LOG_FILE"].as_str(),
            Some(
                split_mcp_log_path(tmp.path())
                    .to_string_lossy()
                    .as_ref()
                    .to_owned()
            )
            .as_deref(),
            "the MCP server's log must land in the session dir; got {env}"
        );
        assert!(
            env["RUST_LOG"]
                .as_str()
                .is_some_and(|level| level.contains("tddy_tools=debug")),
            "the dispatch failures worth reading are logged by tddy_tools; got {env}"
        );
    }

    /// The allow-list a Claude session syncs, spelled out here so these tests stay independent of
    /// tddy-core's per-backend table.
    const CLAUDE_GLOBS: &[&str] = &[
        "CLAUDE.md",
        "AGENTS.md",
        ".claude/**",
        ".mcp.json",
        ".agents/**",
    ];

    /// The `max_attachment_bytes` a co-located context read is bounded by, as these tests set it.
    const A_GENEROUS_CONTEXT_CAP: u64 = 64 * 1024 * 1024;

    /// A repository holding no agent guidance at all — the case that proves the notice is written
    /// even when there is nothing to write it in front of.
    fn a_repo_with_no_guidance() -> (
        tempfile::TempDir,
        tddy_session_files::context_sync::LocalWorktreeSource,
    ) {
        let repo = tempfile::tempdir().unwrap();
        let source = tddy_session_files::context_sync::LocalWorktreeSource::new(
            tddy_workspace_bins::git_stub::git_program(),
            repo.path().to_path_buf(),
            CLAUDE_GLOBS.iter().map(ToString::to_string).collect(),
            vec![
                std::path::PathBuf::from("CLAUDE.md"),
                std::path::PathBuf::from("AGENTS.md"),
            ],
            A_GENEROUS_CONTEXT_CAP,
            std::sync::Arc::new(tddy_fs::DiskFs),
        );
        (repo, source)
    }

    #[test]
    fn the_context_dir_tells_the_agent_its_codebase_is_elsewhere() {
        // Given
        let tmp = tempfile::tempdir().unwrap();
        let (_repo, source) = a_repo_with_no_guidance();

        // When
        let context = build_split_context_dir(
            &the_builtin_split_agent(),
            tmp.path(),
            &[],
            CLAUDE_GLOBS,
            &source,
        )
        .expect("context dir");

        // Then — an agent that opened its cwd expecting a repository learns why it is empty
        let claude_md = std::fs::read_to_string(context.join("CLAUDE.md")).expect("CLAUDE.md");
        assert!(
            claude_md.contains("mcp__tddy-tools__"),
            "the notice must name the tools that reach the real codebase; got:\n{claude_md}"
        );
    }

    // ─── the roster's withdrawal, at the flag layer ──────────────────────────────

    /// One roster entry as the codebase daemon serves it over the wire — a name and what it takes
    /// over from the main agent is all a spawn reads off an entry.
    fn an_agent_on_the_roster(
        name: &str,
        replaces: &[&str],
    ) -> tddy_service::proto::session_agents_svc::SessionAgentEntry {
        tddy_service::proto::session_agents_svc::SessionAgentEntry {
            agent_id: format!("{name}@codebase-host"),
            name: name.to_string(),
            daemon_instance_id: "codebase-host".to_string(),
            label: format!("{name} (codebase-host)"),
            model: "qwen2.5-coder:7b".to_string(),
            replaces: replaces.iter().map(|t| (*t).to_string()).collect(),
            tools: vec!["Read".to_string(), "Glob".to_string(), "Grep".to_string()],
            codebase_session_id: String::new(),
            clone_state: 0,
            clone_error: String::new(),
            status: 0,
            last_activity: None,
            kind: 0,
            harness: String::new(),
            placement: 0,
            transport: String::new(),
            permission_policy: String::new(),
        }
    }

    /// The flags a split session spawns with while nothing is attached to it.
    fn split_args_with_no_agents(session_dir: &Path) -> Vec<String> {
        agent_argv::split_claude_extra_args(
            &the_builtin_split_agent(),
            session_dir,
            "/usr/bin/tddy-tools",
            &[],
            &[],
        )
        .expect("extra args")
    }

    /// The split agent as a host with no operator overrides holds it.
    fn the_builtin_split_agent() -> tddy_coding_agent_specs::CodingAgentSpec {
        agent_argv::split_agent_spec(
            &tddy_coding_agent_specs::CodingAgentRegistry::builtin()
                .expect("the built-in coding agents load"),
        )
        .expect("the built-in registry holds the split agent")
    }

    /// The flags a split session spawns with, given the roster its codebase daemon holds.
    fn split_args_for_roster(
        session_dir: &Path,
        agents: &[tddy_service::proto::session_agents_svc::SessionAgentEntry],
    ) -> Vec<String> {
        agent_argv::split_claude_extra_args(
            &the_builtin_split_agent(),
            session_dir,
            "/usr/bin/tddy-tools",
            &[],
            &agent_argv::wire_roster_withdrawals(agents),
        )
        .expect("extra args")
    }

    /// The values of every occurrence of `flag`, in the order the argv carries them.
    fn flag_values<'a>(args: &'a [String], flag: &str) -> Vec<&'a str> {
        args.windows(2)
            .filter(|w| w[0] == flag)
            .map(|w| w[1].as_str())
            .collect()
    }

    #[test]
    fn a_replaced_tool_is_no_longer_pre_approved() {
        // Given
        let tmp = tempfile::tempdir().unwrap();

        // When — an agent on this session's roster has taken Grep over
        let args =
            split_args_for_roster(tmp.path(), &[an_agent_on_the_roster("explorer", &["Grep"])]);

        // Then — the proxied Grep is gone from the pre-approved set, and the rest of the catalog
        // is untouched: the withdrawal is one tool, not the session's whole codebase access
        let allowed = flag_values(&args, "--allowedTools");
        assert!(
            !allowed.contains(&"mcp__tddy-tools__Grep"),
            "a withdrawn tool must not be pre-approved; got {allowed:?}"
        );
        assert!(
            allowed.contains(&"mcp__tddy-tools__Read"),
            "the tools nobody replaced must stay pre-approved; got {allowed:?}"
        );
    }

    #[test]
    fn a_replaced_tool_is_hard_disabled_in_its_proxied_form() {
        // Given
        let tmp = tempfile::tempdir().unwrap();

        // When
        let args =
            split_args_for_roster(tmp.path(), &[an_agent_on_the_roster("explorer", &["Grep"])]);

        // Then — the *proxied* form is the one that matters here. A split session's native Grep is
        // already impossible ([`NATIVE_FILESYSTEM_TOOLS`]), so `mcp__tddy-tools__Grep` is the only
        // route its agent ever had: leaving it merely un-pre-approved leaves it callable through
        // the permission prompt, and withdraws nothing.
        let disallowed = flag_values(&args, "--disallowedTools");
        assert!(
            disallowed.contains(&"mcp__tddy-tools__Grep"),
            "the proxied form of a withdrawn tool must be disallowed; got {disallowed:?}"
        );
    }

    #[test]
    fn the_subagent_tools_are_pre_approved_before_any_agent_is_attached() {
        // Given
        let tmp = tempfile::tempdir().unwrap();

        // When — a session nobody has attached anything to yet
        let args = split_args_with_no_agents(tmp.path());

        // Then — Claude's own lists are fixed for the life of the process they were passed to,
        // while the roster is live: an operator attaches an agent at minute forty and the main
        // agent must be able to address it without the session being relaunched first. The tools
        // are advertised by `tddy-tools` only while the roster has someone to address, so
        // pre-approving them here grants nothing on a session that has no agents.
        let allowed = flag_values(&args, "--allowedTools");
        for tool in [
            "mcp__tddy-tools__subagent_new_session",
            "mcp__tddy-tools__subagent_prompt",
            "mcp__tddy-tools__subagent_cancel",
        ] {
            assert!(
                allowed.contains(&tool),
                "{tool} must be pre-approved; got {allowed:?}"
            );
        }
    }

    #[test]
    fn an_empty_roster_withdraws_nothing() {
        // Given
        let tmp = tempfile::tempdir().unwrap();

        // When
        let args = split_args_with_no_agents(tmp.path());

        // Then — the ordinary split session, which must not lose anything to the roster machinery
        let allowed = flag_values(&args, "--allowedTools");
        for tool in [
            "mcp__tddy-tools__Read",
            "mcp__tddy-tools__Grep",
            "mcp__tddy-tools__Shell",
        ] {
            assert!(
                allowed.contains(&tool),
                "{tool} must stay pre-approved; got {allowed:?}"
            );
        }
        let disallowed = flag_values(&args, "--disallowedTools");
        assert!(
            !disallowed.contains(&"mcp__tddy-tools__Read"),
            "nothing proxied may be disallowed while the roster is empty; got {disallowed:?}"
        );
    }

    #[test]
    fn a_replaced_tool_is_spelled_as_the_catalog_spells_it() {
        // When — a def wrote its replacement in the casing a human types
        let withdrawals =
            agent_argv::wire_roster_withdrawals(&[an_agent_on_the_roster("explorer", &["grep"])]);

        // Then — normalized to the exec-catalog name, or the allowlist it feeds would drop nothing
        assert_eq!(
            withdrawals,
            vec![("explorer".to_string(), vec!["Grep".to_string()])]
        );
    }

    #[test]
    fn the_context_dir_names_the_agent_a_withdrawn_tool_went_to() {
        // Given
        let tmp = tempfile::tempdir().unwrap();

        // When
        let (_repo, source) = a_repo_with_no_guidance();
        let context = build_split_context_dir(
            &the_builtin_split_agent(),
            tmp.path(),
            &agent_argv::wire_roster_withdrawals(&[an_agent_on_the_roster("explorer", &["Grep"])]),
            CLAUDE_GLOBS,
            &source,
        )
        .expect("context dir");

        // Then — a main agent that finds `Grep` refused mid-turn is told where it went, rather
        // than being left to discover a tool it was offered is not callable
        let claude_md = std::fs::read_to_string(context.join("CLAUDE.md")).expect("CLAUDE.md");
        assert!(
            claude_md.contains("Grep \u{2014} handled by the `explorer` subagent"),
            "the notice must tie the withdrawn tool to the agent serving it; got:\n{claude_md}"
        );
    }
}

/// Unit tests for the **co-located jailed-codebase** tool env — the one seam the sandboxed-codebase
/// placement adds beside [`split_remote_tool_env`].
///
/// These live here rather than in a `tddy-daemon` acceptance suite because the env is a `pub`
/// construction over no I/O: asserting it directly reads better than standing a daemon up, and the
/// assertion that matters is *which fields are left unset*, which an integration test can only
/// observe indirectly.
///
/// PRD: docs/ft/daemon/amendments/PRD-2026-09-18-sandboxed-codebase-from-the-web.md
#[cfg(test)]
mod colocated_jail_tool_env_tests {
    use super::colocated_jail_tool_env;

    const THIS_DAEMON_URL: &str = "http://127.0.0.1:8787";
    const AGENT_SESSION: &str = "019d105b-ac0f-78d3-9a89-409731145a36";
    const CHECKOUT_SESSION: &str = "019d105b-ac0f-78d3-9a89-409731145a99";
    const AGENT_TOKEN: &str = "a-token-minted-for-the-agent";

    #[test]
    fn a_jailed_codebase_agent_reaches_its_checkout_over_this_daemons_own_url() {
        // Given a jailed checkout held by this daemon
        // When
        let env = colocated_jail_tool_env(THIS_DAEMON_URL, CHECKOUT_SESSION, AGENT_TOKEN, None);

        // Then this daemon's own URL is the route. `split_remote_tool_env` blanks it for the
        // opposite reason — there the URL answers, but from the wrong host's filesystem.
        assert_eq!(env.daemon_url, THIS_DAEMON_URL);
    }

    #[test]
    fn a_jailed_codebase_agent_is_pointed_at_the_workspace_session_not_its_own() {
        // Given an agent session and the workspace session holding its checkout
        // When
        let env = colocated_jail_tool_env(THIS_DAEMON_URL, CHECKOUT_SESSION, AGENT_TOKEN, None);

        // Then the agent's MCP addresses the checkout. Its own id resolves to a session with no
        // worktree, and — decisively — one that `exec_tool_route` would answer `HostWorktree` for,
        // running every tool call unconfined.
        assert_eq!(env.session_id, CHECKOUT_SESSION);
        assert_ne!(env.session_id, AGENT_SESSION);
    }

    #[test]
    fn a_jailed_codebase_agent_is_given_no_livekit_transport() {
        // Given both halves on this host
        // When
        let env = colocated_jail_tool_env(THIS_DAEMON_URL, CHECKOUT_SESSION, AGENT_TOKEN, None);

        // Then nothing LiveKit is configured — the placement must start on a daemon that has never
        // joined a common room, and a half-set transport is how it would silently stop doing so.
        assert_eq!(env.livekit_url, None);
        assert_eq!(env.livekit_room, None);
        assert_eq!(env.server_identity, None);
        assert_eq!(env.livekit_token, None);
    }

    #[test]
    fn a_jailed_codebase_agent_names_no_peer_daemon() {
        // Given both halves on this host
        // When
        let env = colocated_jail_tool_env(THIS_DAEMON_URL, CHECKOUT_SESSION, AGENT_TOKEN, None);

        // Then there is no forwarding hint: `daemon_instance_id` is the hop a split takes to reach
        // another host, and this placement has no hop to make.
        assert_eq!(env.daemon_instance_id, None);
    }

    #[test]
    fn a_jailed_codebase_agent_carries_its_own_minted_token() {
        // Given a token minted for the agent, not the caller's own credential
        // When
        let env = colocated_jail_tool_env(THIS_DAEMON_URL, CHECKOUT_SESSION, AGENT_TOKEN, None);

        // Then it is what the agent presents — the caller's token is proof of who asked and is
        // never forwarded, exactly as on the split path.
        assert_eq!(env.session_token, AGENT_TOKEN);
    }

    #[test]
    fn a_jailed_codebase_agents_env_exports_no_livekit_variables() {
        // Given the env as the spawner will export it
        let env = colocated_jail_tool_env(THIS_DAEMON_URL, CHECKOUT_SESSION, AGENT_TOKEN, None);

        // When
        let exported: Vec<String> = env.env_pairs().into_iter().map(|(key, _)| key).collect();

        // Then no TDDY_REMOTE_LIVEKIT_* reaches the process. `env_pairs` skips `None`, so this is
        // the end-to-end form of the assertion above: a field set by mistake would appear here.
        assert!(
            !exported.iter().any(|key| key.contains("LIVEKIT")),
            "a co-located jailed checkout needs no LiveKit; exported {exported:?}"
        );
        assert!(
            exported.iter().any(|key| key == "TDDY_REMOTE_DAEMON_URL"),
            "the HTTP route to this daemon must be exported; exported {exported:?}"
        );
    }
}

/// The withdrawal contract the **sandboxed codebase** placement rests on.
///
/// That placement runs `claude` unconfined on this host and puts the checkout in a jail, so the
/// only thing standing between the agent and the host filesystem is `--disallowedTools`. It reuses
/// [`split_claude_extra_args`] verbatim, because a split agent needs exactly the same argv for
/// exactly the same reason — the difference between the two placements is where the checkout is,
/// not what the agent is allowed to touch.
///
/// **These pass today.** They are a regression guard, not a specification of new behaviour: they
/// exist so that narrowing `NATIVE_FILESYSTEM_TOOLS`, or making the allowlist conditional, fails
/// here rather than silently un-confining a placement whose whole claim is this list. Without
/// them, the jailed-codebase placement would depend on a shared builder with no test asserting the
/// dependency.
///
/// PRD: docs/ft/daemon/amendments/PRD-2026-09-18-sandboxed-codebase-from-the-web.md
#[cfg(test)]
mod withdrawal_contract_tests {
    use super::agent_argv::{split_agent_spec, split_claude_extra_args};
    use std::path::Path;

    /// Every native route to a filesystem or a shell. An unconfined agent that kept any one of
    /// these could reach around the jail holding its checkout.
    const EVERY_NATIVE_ROUTE_TO_THE_HOST: &[&str] = &[
        "Read",
        "Write",
        "Edit",
        "MultiEdit",
        "NotebookEdit",
        "Grep",
        "Glob",
        "LS",
        "Bash",
        "BashOutput",
        "KillShell",
    ];

    fn args_for_a_session_with_no_roster(session_dir: &Path) -> Vec<String> {
        let spec = split_agent_spec(
            &tddy_coding_agent_specs::CodingAgentRegistry::builtin()
                .expect("the built-in coding agents load"),
        )
        .expect("the built-in registry holds the split agent");
        split_claude_extra_args(&spec, session_dir, "/usr/bin/tddy-tools", &[], &[])
            .expect("building the withdrawal argv must not fail")
    }

    fn values_of(flag: &str, args: &[String]) -> Vec<String> {
        args.windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1].clone())
            .collect()
    }

    #[test]
    fn the_agent_argv_withdraws_every_native_route_to_the_host() {
        // Given a session directory to write the MCP config into
        let session = tempfile::tempdir().expect("session tempdir");

        // When
        let args = args_for_a_session_with_no_roster(session.path());

        // Then not one native filesystem or shell tool survives
        let disallowed = values_of("--disallowedTools", &args);
        for tool in EVERY_NATIVE_ROUTE_TO_THE_HOST {
            assert!(
                disallowed.iter().any(|t| t == tool),
                "{tool} must be withdrawn — it is a route to the host the jail does not cover; \
                 --disallowedTools carried {disallowed:?}"
            );
        }
    }

    #[test]
    fn the_agent_argv_keeps_the_mcp_tool_forms_it_is_left_with() {
        // Given a session directory
        let session = tempfile::tempdir().expect("session tempdir");

        // When
        let args = args_for_a_session_with_no_roster(session.path());

        // Then the proxied forms survive. Withdrawing these too would leave the agent no route to
        // the checkout at all, which is a broken session rather than a confined one.
        let disallowed = values_of("--disallowedTools", &args);
        assert!(
            !disallowed
                .iter()
                .any(|tool| tool.starts_with("mcp__tddy-tools__")),
            "the MCP forms are the only route left to the code; --disallowedTools carried \
             {disallowed:?}"
        );
        let allowed = values_of("--allowedTools", &args);
        assert!(
            allowed
                .iter()
                .any(|tool| tool.starts_with("mcp__tddy-tools__")),
            "the MCP forms must be pre-approved, or every tool call meets a permission prompt; \
             --allowedTools carried {allowed:?}"
        );
    }

    #[test]
    fn the_agent_loads_no_mcp_configuration_but_its_own() {
        // Given a session directory
        let session = tempfile::tempdir().expect("session tempdir");

        // When
        let args = args_for_a_session_with_no_roster(session.path());

        // Then `--strict-mcp-config` is present. Without it the operator's own user-scoped MCP
        // servers load beside `tddy-tools` — on *this* host, under `mcp__*` names the disallowlist
        // does not cover, which is a route around the jail that no tool list can close.
        assert!(
            args.iter().any(|arg| arg == "--strict-mcp-config"),
            "the withdrawal must be impossible to route around, not merely the default; got \
             {args:?}"
        );
    }
}

#[cfg(test)]
mod roster_seed_tests {
    use super::agent_argv::roster_seed_env_pairs;
    use tddy_service::proto::session_agents_svc::{SessionAgentEntry, SessionAgentRoster};

    fn a_roster_attaching(agent_ids: &[&str]) -> SessionAgentRoster {
        SessionAgentRoster {
            rev: 1,
            agents: agent_ids
                .iter()
                .map(|id| SessionAgentEntry {
                    agent_id: (*id).to_string(),
                    replaces: vec!["Grep".to_string()],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    /// The host-run agent's `tddy-tools` is told the roster its spawn already read, so its first
    /// `tools/list` can address the agents in it before any stream frame has arrived.
    #[test]
    fn hands_the_agent_the_roster_the_spawn_read() {
        let roster = a_roster_attaching(&["Gemma Local Coder@a-daemon"]);

        let pairs = roster_seed_env_pairs(&roster);

        let [(key, value)] = pairs.as_slice() else {
            panic!("exactly one seed pair expected; got {pairs:?}");
        };
        assert_eq!(key, tddy_discovery::roster::ROSTER_SEED_ENV);
        assert_eq!(
            tddy_discovery::roster::roster_seed_from_value(value),
            Ok(roster),
            "the agent must be handed back exactly the roster the spawn read"
        );
    }

    /// A roster with nobody in it has nothing to prepare, and later attaches arrive over the stream.
    #[test]
    fn hands_over_nothing_for_a_roster_with_no_agent() {
        assert!(roster_seed_env_pairs(&a_roster_attaching(&[])).is_empty());
    }
}

#[cfg(test)]
mod split_session_pointer_tests {
    use std::path::Path;

    use pretty_assertions::assert_eq;
    use tddy_core::backend::RemoteToolEnv;
    use tddy_core::session_pointer::SessionPointerOwner;

    use super::split_session_pointer;

    fn a_split_transport() -> RemoteToolEnv {
        RemoteToolEnv {
            daemon_url: String::new(),
            daemon_socket: None,
            session_id: "the-codebase-session".to_string(),
            session_token: "the-agent-token".to_string(),
            daemon_instance_id: Some("workstation-b".to_string()),
            livekit_url: Some("ws://livekit.test:7880".to_string()),
            livekit_room: Some("session-the-agent-session".to_string()),
            server_identity: Some("daemon-workstation-a".to_string()),
            livekit_token: Some("a-scoped-join-jwt".to_string()),
        }
    }

    #[test]
    fn a_split_session_pointer_carries_its_transport_by_variable_name() {
        // Given the transport a split agent reaches its codebase session with
        let transport = a_split_transport();

        // When its context dir's pointer is built
        let pointer = split_session_pointer(
            &transport,
            Path::new("/sessions/s1/context"),
            Path::new("/sessions/s1"),
        );

        // Then the pointer's remote map is that transport, variable for variable
        assert_eq!(pointer.remote, transport.env_pairs().into_iter().collect());
    }

    #[test]
    fn a_split_session_pointer_is_owned_by_this_daemon_on_this_host() {
        // Given the transport a split agent reaches its codebase session with
        let transport = a_split_transport();

        // When its context dir's pointer is built
        let pointer = split_session_pointer(
            &transport,
            Path::new("/sessions/s1/context"),
            Path::new("/sessions/s1"),
        );

        // Then a tddy-tools on this host refuses it once this daemon is gone
        assert_eq!(pointer.owner, Some(SessionPointerOwner::this_process()));
    }

    #[test]
    fn a_split_session_pointer_names_its_context_dir_and_no_socket() {
        // Given the transport a split agent reaches its codebase session with
        let transport = a_split_transport();

        // When its context dir's pointer is built
        let pointer = split_session_pointer(
            &transport,
            Path::new("/sessions/s1/context"),
            Path::new("/sessions/s1"),
        );

        // Then it stands in for the repo the agent does not have, and names no workflow listener
        assert_eq!(
            (
                pointer.repo_dir.as_path(),
                pointer.session_dir.as_deref(),
                pointer.socket
            ),
            (
                Path::new("/sessions/s1/context"),
                Some(Path::new("/sessions/s1")),
                None
            )
        );
    }
}
