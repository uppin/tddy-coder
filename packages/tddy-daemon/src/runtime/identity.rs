//! What `build` settles before it mounts a service: the data directory, the host registry, the
//! signing identity, the room-token minter and the auth entries every other service is gated by.

use super::*;
use tddy_credentials::SessionVaults;
use tddy_credentials_api::api::{CredentialVaultPorts, CredentialVaults, UnlockGate};
use tddy_daemon_auth::DaemonSigningKey;
use tddy_daemon_auth_session_tokens::{
    KeyDirectory, SessionTokens, StandaloneKeyDirectory, AUTH_LOG_TARGET,
};
use tddy_daemon_kernel::SessionUserResolver;
use tddy_daemon_livekit::common_room_supervisor::CommonRoomTarget;
use tddy_daemon_livekit::livekit_peer_discovery::{AdvertisedSigningKey, CommonRoomPeerRegistry};

// TODO(restructure-engine): the decomposition of `runtime::build` (D1) is a hand edit around
// `BuildContext`; every body below is a verbatim slice of the old function.

/// The inputs everything else is derived from.
pub(super) struct Keys {
    pub(super) tddy_data_dir: PathBuf,
    pub(super) auth_config: DaemonConfig,
    pub(super) host_registry: Arc<dyn tddy_session_lifecycle::host_registry::HostRegistry>,
    pub(super) common_room_peers: Option<(CommonRoomTarget, Arc<CommonRoomPeerRegistry>)>,
    pub(super) room_tokens: Arc<dyn tddy_daemon_extensions::RoomTokenMinter>,
}

/// [`Keys`] and what was built on the session identity.
pub(super) struct Identity {
    pub(super) keys: Keys,
    /// This daemon's Ed25519 identity — loaded (or generated on first boot) unconditionally, with
    /// or without a `github:` block. What `#keyring`'s peer advertisements are signed with.
    pub(super) signing_key: DaemonSigningKey,
    pub(super) user_resolver: SessionUserResolver,
    /// Who holds a token, principal and all — the host prompt handlers gate on it
    /// (`#key-unlock` 3/7).
    pub(super) caller_resolver: tddy_daemon_kernel::SessionCallerResolver,
    pub(super) session_tokens: SessionTokens,
    pub(super) credential_vaults: Option<Arc<SessionVaults>>,
    /// The daemon's one throttle over vault passphrases — the `Arc` the auth entries throttle
    /// `UnlockVault` through, shared with the launch gate's vault prompt (`#vault-prompt` 3/5).
    pub(super) unlock_throttle: Arc<tddy_credentials::UnlockThrottle>,
    pub(super) advertised_signing_key: AdvertisedSigningKey,
    pub(super) rpc_entries: Vec<tddy_rpc::ServiceEntry>,
}

impl Identity {
    pub(super) fn assemble(
        config: &DaemonConfig,
        options: &RuntimeOptions,
    ) -> anyhow::Result<Self> {
        let (web_host, web_port) = web_address(config)?;
        let keys = Keys::resolve(config, options)?;
        let room_tokens = Arc::clone(&keys.room_tokens);
        // The session identity every daemon holds, `github:` or not: the key is loaded — or
        // generated on first boot — unconditionally, and the verifier, the resolver and the
        // room-JWT mint are built on it. The key directory resolves a peer's key from the common
        // room's roster, or nothing at all on a daemon that joined no room.
        let directory: Arc<dyn KeyDirectory> = match &keys.common_room_peers {
            Some((_, registry)) => Arc::new(
                crate::common_room_key_directory::CommonRoomKeyDirectory::new(Arc::clone(registry)),
            ),
            None => Arc::new(StandaloneKeyDirectory),
        };
        let session = tddy_daemon_auth::build_session_identity(
            &keys.auth_config,
            directory,
            Arc::clone(&room_tokens),
            &tddy_fs::DiskFs,
        )?;
        log::info!(
            target: AUTH_LOG_TARGET,
            "signing session tokens as key {}",
            session.signing_key.key_id()
        );
        // What `github:` turns on — and what its absence leaves off — said once at startup,
        // naming the block an operator would add to turn it on.
        if keys.auth_config.github.is_none() {
            log::info!(
                target: AUTH_LOG_TARGET,
                "no `github:` block — GitHub sign-in, the credential vault and first-login \
                 enrolment are off; session tokens are signed with key {}",
                session.signing_key.key_id()
            );
        }
        let fs: Arc<dyn tddy_fs_contract::Fs> = Arc::new(tddy_fs::DiskFs);
        let storage = tddy_daemon_auth::credential_vault_storage(&*fs, &keys.auth_config)?;
        let credential_vaults = storage.map(|s| {
            Arc::new(
                tddy_credentials::SessionVaults::new(Arc::clone(&fs), s.dir)
                    .with_pending_lifetime(s.lifetimes.pending)
                    .with_idle_lifetime(s.lifetimes.idle),
            )
        });
        let unlock_throttle = Arc::new(tddy_credentials::UnlockThrottle::default());
        let auth_result = tddy_daemon_auth::build_auth_entries_admitting(
            &keys.auth_config,
            (web_host.as_str(), web_port),
            &session.tokens,
            first_login_enrolment(config, options)?,
            credential_vaults.as_ref().map(|v| CredentialVaultPorts {
                vaults: Arc::clone(v) as Arc<dyn CredentialVaults>,
                unlock_throttle: Arc::clone(&unlock_throttle) as Arc<dyn UnlockGate>,
            }),
            &tddy_github::RealGitHubAuthPort,
        )?;

        // The room-JWT mint the web UI joins rooms through. Gated on the same session token as every
        // other daemon RPC — anything that can reach `/rpc` can call it, and a JWT it minted is
        // admission to a LiveKit room. See `tddy_daemon_auth::build_token_service_entry`.
        let mut rpc_entries = session.entries;
        rpc_entries.extend(auth_result.entries);
        if let Some(entry) = tddy_daemon_auth::build_token_service_entry(
            config,
            Some(&session.user_resolver),
            room_tokens,
            tddy_service::TokenServiceImpl::authenticated,
        ) {
            rpc_entries.push(entry);
        }
        // What the common room is told about this daemon's key, so a peer holding one of its tokens
        // can find the key that verifies it.
        let advertised_signing_key =
            crate::common_room_key_directory::advertised_signing_key(&session.signing_key);
        Ok(Self {
            keys,
            signing_key: session.signing_key.clone(),
            user_resolver: session.user_resolver,
            caller_resolver: session.caller_resolver,
            session_tokens: session.tokens,
            credential_vaults,
            unlock_throttle,
            advertised_signing_key,
            rpc_entries,
        })
    }
}

/// The host and port the OAuth redirect URI is synthesised from.
fn web_address(config: &DaemonConfig) -> anyhow::Result<(String, u16)> {
    let web_host = config
        .listen
        .web_host
        .clone()
        .unwrap_or_else(|| "0.0.0.0".to_string());
    // Only used to synthesise the OAuth redirect URI a login comes back to. Absent, no login could
    // complete, so there is nothing to assemble.
    let web_port = config
        .listen
        .web_port
        .ok_or_else(|| anyhow::anyhow!("config.listen.web_port is required"))?;
    Ok((web_host, web_port))
}

fn auth_config_for(
    config: &DaemonConfig,
    options: &RuntimeOptions,
    tddy_data_dir: &std::path::Path,
) -> DaemonConfig {
    // The override reaches the auth services and stops there: `config` is what the settings service
    // persists, and a host-chosen callback address written into an operator's file would be a value
    // they never set — and would send a browser sign-in to loopback on some other machine.
    let mut auth_config = match &options.oauth_redirect_uri {
        Some(redirect_uri) => {
            let mut overridden = config.clone();
            if let Some(github) = overridden.github.as_mut() {
                github.redirect_uri = Some(redirect_uri.clone());
            }
            overridden
        }
        None => config.clone(),
    };
    // The data directory the rest of this runtime resolved — `TDDY_DATA_DIR` included — so that
    // with no `auth_storage` the signing key lives under the same directory as everything else
    // this daemon keeps, rather than under a second reading of the rule.
    auth_config.tddy_data_dir = Some(tddy_data_dir.to_path_buf());
    auth_config
}

impl Keys {
    fn resolve(config: &DaemonConfig, options: &RuntimeOptions) -> anyhow::Result<Self> {
        let tddy_data_dir = tddy_data_dir_for(config);
        let auth_config = auth_config_for(config, options, &tddy_data_dir);
        // One registry of durable host sightings for the whole daemon: peer discovery writes into it
        // and the `ListKnownHosts` handler reads it back. Two instances over the same directory would
        // each hold their own write lock, so a sighting and an RPC-time read could disagree.
        let host_registry: Arc<dyn tddy_session_lifecycle::host_registry::HostRegistry> = Arc::new(
            tddy_session_lifecycle::host_registry::FileHostRegistry::with_fs(
                tddy_session_lifecycle::host_registry::host_registry_dir(&tddy_data_dir),
                std::sync::Arc::new(tddy_fs::DiskFs),
            ),
        );
        // The common room this daemon joins, if any, and its roster. Built before the identity because
        // the roster is also where peers' session-token keys are read from: a token a peer minted is
        // verified against the key that peer advertises here. Resolved once, so the key directory and
        // peer discovery below cannot disagree about whether there is a room.
        let common_room_peers =
            CommonRoomTarget::from_livekit(config.livekit.as_ref()).map(|target| {
                let registry = Arc::new(
                    tddy_daemon_livekit::livekit_peer_discovery::CommonRoomPeerRegistry::new()
                        .with_host_registry(Arc::clone(&host_registry)),
                );
                (target, registry)
            });
        // Decided once, here, from the `livekit:` block: everything that mints a room token — the two
        // auth mints and screen sharing's bridges — asks this one minter.
        let room_tokens =
            tddy_daemon_livekit::room_tokens::room_token_minter(config.livekit.as_ref());
        // The signing key itself is [`tddy_daemon_auth::build_session_identity`]'s to load — one
        // load, once — and is carried on [`Identity`].
        Ok(Self {
            tddy_data_dir,
            auth_config,
            host_registry,
            common_room_peers,
            room_tokens,
        })
    }
}
