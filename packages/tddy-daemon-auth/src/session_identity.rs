//! The session identity every daemon holds, whether or not it signs anybody in with GitHub.
//!
//! A daemon's signing identity — its own Ed25519 key, the verifier over its own and its peers'
//! keys, the resolver that turns a session token into a GitHub login, and the
//! `auth.LiveKitTokenService` mint the web UI joins rooms through — has nothing to do with
//! `github:`. That block is what turns on *GitHub sign-in* (`auth.AuthService`), the credential
//! vaults and first-login enrolment; the identity beneath it is unconditional
//! ([`build_session_identity`]), so a daemon with no `github:` block still signs and verifies
//! tokens, mounts its session services and is a whole peer on its common room.

use std::sync::Arc;

use tddy_daemon_extensions::{IntegrationState, RoomTokenMinter};
use tddy_daemon_kernel_api::api::{
    CallerPrincipal, SessionCaller, SessionCallerResolver, SessionUserResolver,
};
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_rpc::ServiceEntry;

use crate::auth::entry_parts::livekit_token_service_entry;
use crate::auth::github_provider_kind;
use crate::signing_key::{load_signing_key, DaemonSigningKey, KeyDirectory, SessionTokens};

/// The `github:` block's entry on the daemon's integration status board.
pub const GITHUB_INTEGRATION_ID: &str = "github";

/// A daemon's session identity, held whether or not it signs anybody in with GitHub.
pub struct SessionIdentity {
    /// This daemon's own Ed25519 identity — generated on first boot, never regenerated.
    pub signing_key: DaemonSigningKey,
    /// The signer and verifier every session token this daemon mints or accepts goes through.
    pub tokens: SessionTokens,
    /// Turns a session token into the GitHub login it names — the identity function every gated
    /// RPC is authorized through.
    pub user_resolver: SessionUserResolver,
    /// Turns a session token into the login it acts for **and the kind of credential it is** —
    /// the resolver a surface that must tell an operator's own sign-in from an agent's or a
    /// relay's token reads (`#key-unlock` 3/7).
    pub caller_resolver: SessionCallerResolver,
    /// The RPC entries the session identity serves — `auth.LiveKitTokenService`, the room-JWT
    /// mint the web UI joins rooms through.
    pub entries: Vec<ServiceEntry>,
}

/// Build the session identity of the daemon described by `config`: load (or generate on first
/// boot) its signing key, and build the verifier, the resolver and the room-token mint on it.
///
/// `directory` resolves a peer's public key from the key id a peer's token names — the common
/// room's registry on a daemon that joined one, [`crate::StandaloneKeyDirectory`] on one that
/// did not. `minter` is the room-token mint every surface of this daemon shares.
///
/// Unconditional on purpose: the key was never GitHub's. Only [`crate::build_auth_entries_admitting`]
/// — GitHub sign-in, the credential vaults, first-login enrolment — depends on a `github:` block.
pub fn build_session_identity(
    config: &DaemonConfig,
    directory: Arc<dyn KeyDirectory>,
    minter: Arc<dyn RoomTokenMinter + 'static>,
    fs: &dyn tddy_fs_contract::Fs,
) -> anyhow::Result<SessionIdentity> {
    let signing_key = load_signing_key(config, fs)?;
    let tokens = SessionTokens::new(&signing_key, directory);
    let user_resolver = session_user_resolver(&tokens);
    let caller_resolver = session_caller_resolver(&tokens);
    let entries = vec![livekit_token_service_entry(config, minter, &user_resolver)];
    Ok(SessionIdentity {
        signing_key,
        tokens,
        user_resolver,
        caller_resolver,
        entries,
    })
}

/// Verify the token's signature/expiry under the key it names and extract the login. Only
/// access-kind tokens authenticate an RPC — a long-lived refresh token is rejected here so it
/// cannot be used as an RPC credential.
pub(crate) fn session_user_resolver(tokens: &SessionTokens) -> SessionUserResolver {
    let verifier = Arc::clone(tokens.verifier());
    let user_resolver: SessionUserResolver = Arc::new(move |token: &str| {
        verifier
            .verify_now(token)
            .ok()
            .filter(|c| c.kind == tddy_github_api::api::TokenKind::Access)
            .map(|c| c.login)
    });
    user_resolver
}

/// Verify the token's signature/expiry under the key it names and extract the login **and the
/// principal** the token was minted for. Only access-kind tokens authenticate an RPC, exactly as
/// [`session_user_resolver`] refuses them.
///
/// The principal is read from the signed claims, so a user's token cannot be rewritten to claim
/// an agent's: `None` is the operator's own sign-in — the claim is omitted from a user's token —
/// and a relay principal is a daemon's credential, never a person's.
pub(crate) fn session_caller_resolver(tokens: &SessionTokens) -> SessionCallerResolver {
    let verifier = Arc::clone(tokens.verifier());
    let caller_resolver: SessionCallerResolver = Arc::new(move |token: &str| {
        verifier
            .verify_now(token)
            .ok()
            .filter(|c| c.kind == tddy_github_api::api::TokenKind::Access)
            .map(|c| SessionCaller {
                login: c.login,
                principal: match c.principal {
                    None => CallerPrincipal::Operator,
                    Some(tddy_github_api::api::TokenPrincipal::Agent) => CallerPrincipal::Agent,
                    Some(tddy_github_api::api::TokenPrincipal::Relay) => CallerPrincipal::Relay,
                },
            })
    });
    caller_resolver
}

/// What the `github:` block alone says about GitHub sign-in, for the integration status board.
///
/// No block is [`IntegrationState::Disabled`] — sign-in is off, deliberately and completely. A
/// block that names a provider (the stub, or a `client_id`) is [`IntegrationState::Connected`]:
/// the provider is registered, which is all the wiring can know at startup. A block naming
/// neither is [`IntegrationState::Misconfigured`] — the daemon starts no auth service for it, and
/// this is where an operator is told why.
pub fn github_sign_in_state(config: &DaemonConfig) -> IntegrationState {
    match config.github.as_ref() {
        None => IntegrationState::Disabled,
        Some(github) => match github_provider_kind(github) {
            Some(_) => IntegrationState::Connected,
            None => IntegrationState::Misconfigured {
                missing: vec!["github.client_id".to_string()],
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signing_key::signing_key_path;
    use tddy_daemon_kernel_config::GitHubConfig;

    /// A daemon with no `github:` block, keeping its state in `dir`.
    fn a_daemon_with_no_github_block(dir: &std::path::Path) -> DaemonConfig {
        DaemonConfig {
            tddy_data_dir: Some(dir.join("tddy")),
            ..DaemonConfig::default()
        }
    }

    /// A room-token minter over no LiveKit block — the identity is built with one regardless,
    /// and `auth.LiveKitTokenService` is what refuses to mint from it.
    fn a_minter() -> Arc<dyn RoomTokenMinter> {
        Arc::new(tddy_daemon_extensions::NoRoomTokens)
    }

    #[test]
    fn loads_a_signing_key_for_a_daemon_with_no_github_block() {
        // Given a daemon whose `daemon.yaml` carries no `github:` block
        let dir = tempfile::tempdir().unwrap();
        let config = a_daemon_with_no_github_block(dir.path());

        // When its session identity is built
        let identity = build_session_identity(
            &config,
            Arc::new(crate::StandaloneKeyDirectory),
            a_minter(),
            &tddy_fs_testing::DiskFs,
        )
        .expect("the session identity builds without GitHub");

        // Then the daemon holds a signing key of its own, persisted where a restart finds it
        assert!(signing_key_path(&config)
            .expect("the config names a key directory")
            .exists());
        assert_eq!(
            identity.signing_key.key_id(),
            load_signing_key(&config, &tddy_fs_testing::DiskFs)
                .expect("the same key reloads")
                .key_id()
        );
    }

    #[test]
    fn serves_the_room_token_mint_without_github() {
        // Given a daemon with no `github:` block
        let dir = tempfile::tempdir().unwrap();
        let config = a_daemon_with_no_github_block(dir.path());

        // When its session identity is built
        let identity = build_session_identity(
            &config,
            Arc::new(crate::StandaloneKeyDirectory),
            a_minter(),
            &tddy_fs_testing::DiskFs,
        )
        .expect("the session identity builds");

        // Then it registers the room-JWT mint — the entry the session identity owns, GitHub or not
        let names: Vec<&str> = identity.entries.iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["auth.LiveKitTokenService"]);
    }

    #[test]
    fn resolves_the_tokens_its_own_key_signed() {
        // Given a daemon with no `github:` block, and a token its own key signed
        let dir = tempfile::tempdir().unwrap();
        let config = a_daemon_with_no_github_block(dir.path());
        let identity = build_session_identity(
            &config,
            Arc::new(crate::StandaloneKeyDirectory),
            a_minter(),
            &tddy_fs_testing::DiskFs,
        )
        .expect("the session identity builds");
        let token = identity
            .tokens
            .signer()
            .mint_access(&an_operator("operator"));

        // When the identity's resolver resolves it
        let login = (identity.user_resolver)(&token);

        // Then it maps to the token's GitHub login — the daemon authenticates its own mints with
        // no `github:` block at all
        assert_eq!(login.as_deref(), Some("operator"));
    }

    #[test]
    fn resolves_an_operators_own_token_as_the_operator_principal() {
        // Given a daemon, and an access token its own key signed for the operator's sign-in
        let dir = tempfile::tempdir().unwrap();
        let config = a_daemon_with_no_github_block(dir.path());
        let identity = build_session_identity(
            &config,
            Arc::new(crate::StandaloneKeyDirectory),
            a_minter(),
            &tddy_fs_testing::DiskFs,
        )
        .expect("the session identity builds");
        let token = identity
            .tokens
            .signer()
            .mint_access(&an_operator("operator"));

        // When the identity's caller resolver resolves it
        let caller = (identity.caller_resolver)(&token);

        // Then it is the operator's own credential for their login
        assert_eq!(
            caller,
            Some(SessionCaller {
                login: "operator".to_string(),
                principal: CallerPrincipal::Operator,
            })
        );
    }

    #[test]
    fn resolves_an_agents_token_as_the_agent_principal() {
        // Given a daemon, and a token its own key minted for a session's agent
        let dir = tempfile::tempdir().unwrap();
        let config = a_daemon_with_no_github_block(dir.path());
        let identity = build_session_identity(
            &config,
            Arc::new(crate::StandaloneKeyDirectory),
            a_minter(),
            &tddy_fs_testing::DiskFs,
        )
        .expect("the session identity builds");
        let token = identity.tokens.signer().mint_agent(
            &an_operator("operator"),
            std::time::Duration::from_secs(60),
            "session-1",
        );

        // When the identity's caller resolver resolves it
        let caller = (identity.caller_resolver)(&token);

        // Then it names the login it acts for, as an agent's credential
        assert_eq!(
            caller,
            Some(SessionCaller {
                login: "operator".to_string(),
                principal: CallerPrincipal::Agent,
            })
        );
    }

    #[test]
    fn resolves_a_daemons_relay_token_as_the_relay_principal() {
        // Given a daemon, and a relay token its own key minted
        let dir = tempfile::tempdir().unwrap();
        let config = a_daemon_with_no_github_block(dir.path());
        let identity = build_session_identity(
            &config,
            Arc::new(crate::StandaloneKeyDirectory),
            a_minter(),
            &tddy_fs_testing::DiskFs,
        )
        .expect("the session identity builds");
        let token = identity
            .tokens
            .signer()
            .mint_relay(&an_operator("operator"), std::time::Duration::from_secs(60));

        // When the identity's caller resolver resolves it
        let caller = (identity.caller_resolver)(&token);

        // Then it is a relay's credential, never a person's or an agent's
        assert_eq!(
            caller,
            Some(SessionCaller {
                login: "operator".to_string(),
                principal: CallerPrincipal::Relay,
            })
        );
    }

    #[test]
    fn reports_github_sign_in_disabled_without_a_github_block() {
        // Given a daemon with no `github:` block
        let dir = tempfile::tempdir().unwrap();
        let config = a_daemon_with_no_github_block(dir.path());

        // When the board state is derived
        let state = github_sign_in_state(&config);

        // Then GitHub sign-in is off
        assert_eq!(state, IntegrationState::Disabled);
    }

    #[test]
    fn reports_github_sign_in_connected_when_the_block_names_a_provider() {
        // Given a `github:` block with a stub provider
        let config = DaemonConfig {
            github: Some(GitHubConfig {
                stub: Some(true),
                ..GitHubConfig::default()
            }),
            ..DaemonConfig::default()
        };

        // When the board state is derived
        let state = github_sign_in_state(&config);

        // Then the provider is registered
        assert_eq!(state, IntegrationState::Connected);
    }

    #[test]
    fn reports_github_sign_in_misconfigured_when_the_block_names_no_provider() {
        // Given a `github:` block naming neither a stub nor a client id
        let config = DaemonConfig {
            github: Some(GitHubConfig::default()),
            ..DaemonConfig::default()
        };

        // When the board state is derived
        let state = github_sign_in_state(&config);

        // Then the operator is told what the block is missing
        assert_eq!(
            state,
            IntegrationState::Misconfigured {
                missing: vec!["github.client_id".to_string()]
            }
        );
    }

    fn an_operator(login: &str) -> tddy_github_api::api::GitHubUser {
        tddy_github_api::api::GitHubUser {
            id: 1,
            login: login.to_string(),
            avatar_url: String::new(),
            name: login.to_string(),
        }
    }
}
