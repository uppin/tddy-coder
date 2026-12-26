//! The daemon's identity boundary: who a session token belongs to, and every credential the daemon
//! holds on their behalf.
//!
//! Extracted from `tddy-daemon` by `#unbundle` node 4. Its **entire** dependency on the
//! 23,099-line god module was one type alias — `auth.rs:25: use
//! crate::connection_service::SessionUserResolver` — which node 1 moved into
//! `tddy-daemon-kernel`. That is a striking amount of weak coupling behind 2,145 production lines,
//! and it is why this subsystem could leave in an early node.
//!
//! Its four proto services — `auth.AuthService`, `auth.LiveKitTokenService`, `token.TokenService`
//! and `loopback_tunnel.LoopbackTunnelService` — were **already their own protos**, so no wire
//! coordinate changes here and no client migrates.
//!
//! # One key signs one thing
//!
//! Each daemon signs session tokens with an Ed25519 key of its own ([`DaemonSigningKey`]), and
//! `config.livekit.api_secret` signs LiveKit room JWTs and nothing else. A token names the key that
//! signed it, so a daemon verifying a peer's token resolves that key through a [`KeyDirectory`]
//! rather than sharing a secret with it. The daemon holds **one** [`SessionTokens`] and every
//! signer in it — the login flow, the local-socket mint, a split session's agent credential —
//! comes from that one value: a second key would be a second identity no peer was told about.
//!
//! # This crate is smaller than "auth" suggests
//!
//! The host-key path — `host_keypair`, `host_private_key`, `ssh_agent`, `ssh_agent_add`, 1,994
//! production lines — went to `tddy-host-service` in node 1, because `AddHostKey` and
//! `ListHostKeyCandidates` are host-service methods and because that move is what cut the
//! `host_tooling ⇄ ssh_agent` cycle. The boundary is real rather than convenient: **what is left
//! here signs and verifies; what left with node 1 unlocks and loads.**

pub mod account_linking_provider;
pub mod agent_token_renewal;
pub mod auth;
pub mod codex_oauth_relay;
pub mod dev_vault;
pub mod first_login_admission;
pub mod github_pr_credentials;
mod local_token;
pub mod mapped_login;
pub mod session_identity;
pub mod signing_key;
pub mod token_provider;
pub mod vault_lifetimes;

pub use account_linking_provider::github_account_linking_provider;
pub use agent_token_renewal::{AgentTokenRenewalRefusal, RenewedAgentToken};
/// The crate's own surface, at the crate root, so a caller writes `tddy_daemon_auth::…` for the
/// four things the daemon's wiring layer needs and reaches into a module for nothing else.
///
/// `AuthBuildResult::user_resolver` is the daemon's single identity function: every other service,
/// in every other crate, authenticates with a clone of it. It is `Option` because a daemon that
/// can verify no session token at all — [`build_auth_entries`] with no `github:` block, the
/// standalone shape — has no way to resolve one; the daemon's own session identity
/// ([`SessionIdentity`]) is built unconditionally and never is `None`.
pub use auth::{
    build_auth_entries, build_auth_entries_admitting, build_auth_entries_with,
    build_token_service_entry, session_token_authenticator, AuthBuildResult,
    LiveKitTokenServiceImpl,
};
pub use first_login_admission::FirstLoginEnrolment;
pub use local_token::{build_local_token_entry, mint_local_token, LocalTokenError};
pub use mapped_login::{mapped_login_authenticator, mapped_login_gate};
pub use session_identity::{
    build_session_identity, github_sign_in_state, SessionIdentity, GITHUB_INTEGRATION_ID,
};

/// The daemon's own signing identity and the port that resolves peers' keys.
///
/// At the root for the same reason the four above are: `runtime.rs` wires the keypair, the
/// directory implementation and the verifier together, and reaches into no module to do it.
pub use signing_key::{
    load_signing_key, signing_key_path, DaemonSigningKey, DirectorySessionTokenVerifier,
    KeyDirectory, SessionTokens, StandaloneKeyDirectory, SIGNING_KEY_FILE,
};

/// Where the daemon keeps each user's credentials at rest: their own vault, opened by their passphrase
/// or by an unlock key one of their browser lineages holds.
///
/// The type is `tddy-credentials`', not this crate's — `AuthServiceImpl` writes through it at the
/// end of an OAuth exchange and `DaemonSessionHost` reads through it when it looks up an
/// operator's PRs, and neither needs to reach through this crate to do so.
pub use tddy_credentials::SessionVaults;
/// The daemon's one throttle over vault passphrases, shared by `UnlockVault` and the vault
/// passphrase prompt (`#vault-prompt` 3/5). Re-exported for the same reason as [`SessionVaults`]:
/// the auth service throttles through it and the launch gate does too.
pub use tddy_credentials::UnlockThrottle;

/// The log target every record about the daemon's identity boundary goes out under — signing,
/// verification, the key file and `auth_storage` — so an operator filters for one string, and the
/// crates that wire the boundary (`tddy-daemon`'s runtime) log under the same one.
pub const AUTH_LOG_TARGET: &str = "tddy_daemon::auth";

#[cfg(test)]
mod tests {
    use super::*;

    /// A daemon whose `daemon.yaml` carries no `github:` block at all — the state a fresh install
    /// starts in. Its session identity stands anyway: the key is unconditional.
    #[test]
    fn builds_the_session_identity_even_with_no_github_configuration() {
        // Given a daemon with no `github:` block, but a data directory the key can live in
        let (config, _dir) = a_daemon_with_no_github_block();

        // When the identity is built
        let built = build_auth_entries(&config, "127.0.0.1", 8080, tddy_fs_testing::disk_fs())
            .expect("a data directory is all the session identity needs");

        // Then the resolver is real — a token the daemon's own key minted resolves through it —
        // while no GitHub sign-in is served
        let resolver = built
            .user_resolver
            .expect("no `github:` block means no sign-in, never no identity function");
        let token = load_signing_key(&config, &tddy_fs_testing::DiskFs)
            .expect("the daemon's signing key loads")
            .signer()
            .mint_access(&a_github_user("operator"));
        assert_eq!(resolver(&token).as_deref(), Some("operator"));
        assert!(
            built.entries.is_empty(),
            "no `github:` block registers no auth service"
        );
    }

    /// A daemon whose `daemon.yaml` carries no `github:` block at all — the state a fresh install
    /// starts in.
    fn a_daemon_with_no_github_block(
    ) -> (tddy_daemon_kernel::config::DaemonConfig, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.yaml");
        std::fs::write(
            &path,
            format!("tddy_data_dir: \"{}\"\n", dir.path().join("tddy").display()),
        )
        .unwrap();
        std::fs::write(dir.path().join("users.yaml"), "[]\n").unwrap();
        (
            tddy_daemon_kernel::config::DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path)
                .unwrap(),
            dir,
        )
    }

    fn a_github_user(login: &str) -> tddy_github::GitHubUser {
        tddy_github::GitHubUser {
            id: 1,
            login: login.to_string(),
            avatar_url: String::new(),
            name: login.to_string(),
        }
    }
}

#[cfg(test)]
mod unbundle_local_token_tests {
    use std::sync::Arc;

    use tddy_github::SessionTokenSigner;

    use super::{build_local_token_entry, mint_local_token, DaemonSigningKey, SIGNING_KEY_FILE};

    /// A signer over a key of its own, as the daemon's wiring layer would hold.
    fn a_daemons_signer() -> (Arc<SessionTokenSigner>, tempfile::TempDir) {
        let home = tempfile::tempdir().unwrap();
        let key = DaemonSigningKey::load_or_generate_on(
            &tddy_fs_testing::DiskFs,
            &home.path().join(SIGNING_KEY_FILE),
        )
        .expect("a daemon generates a keypair");
        (Arc::new(key.signer()), home)
    }

    #[test]
    fn names_the_service_family_q_moves_to() {
        let (signer, _home) = a_daemons_signer();
        assert_eq!(
            build_local_token_entry(signer).name,
            "local_token.LocalTokenService"
        );
    }

    /// The mint takes an identity the transport resolved. It never reads a socket, which is the whole
    /// reason the credential read stays with the transport and only the signing moves here.
    #[test]
    fn mints_for_an_identity_the_transport_already_resolved() {
        // Given a signer the wiring layer would have installed
        let (signer, _home) = a_daemons_signer();
        build_local_token_entry(signer);

        // When
        let token = mint_local_token("alice").expect("a resolved identity mints");

        // Then
        assert!(!token.is_empty());
    }
}
