//! The gate a caller acting for a user passes: their session token verifies, **and** its login is
//! mapped in this daemon's `users:`.
//!
//! A token alone used to be enough for `daemon_config.DaemonConfigService` and
//! `token.TokenService`, so any login any peer vouches for could read and rewrite a daemon's
//! configuration — its LiveKit secret included — and mint room JWTs. Both gates now apply the
//! same rule every other gated RPC resolves an OS user by: the receiver's own `users:` map, read
//! live ([`LiveUsers`]), so a supervisor reload applies. There is no default OS user and no
//! fallback: an empty map admits nobody.

use std::sync::Arc;

use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_daemon_kernel_config::live_users::LiveUsers;
use tddy_daemon_kernel_config::DaemonConfig;

/// The gate every daemon applies to an RPC that acts for a user: the token resolves to a login
/// **and** that login is mapped in `users`.
///
/// `service_name` is only what the empty-map warning at startup names — a map admitting nobody is
/// a misconfiguration the operator has to see, the way a daemon that can verify nothing once was.
pub fn mapped_login_authenticator(
    user_resolver: &SessionUserResolver,
    users: LiveUsers,
    service_name: &str,
) -> tddy_service_interface::token_minting::SessionTokenAuthenticator {
    if users.is_empty() {
        log::warn!(
            target: tddy_daemon_auth_session_tokens::AUTH_LOG_TARGET,
            "serving {service_name} with an empty `users:` map — every call will be refused. \
             List the logins this daemon serves in users.yaml."
        );
    }
    let resolver = user_resolver.clone();
    Arc::new(move |token: &str| {
        (resolver)(token).is_some_and(|login| users.os_user_for_github(&login).is_some())
    })
}

/// The gate [`crate::build_token_service_entry`] serves: a verified caller whose login `users`
/// maps, or — on a daemon that can verify no session token at all — nobody at all, exactly as the
/// old token-only gate refused.
pub fn mapped_login_gate(
    config: &DaemonConfig,
    user_resolver: Option<&SessionUserResolver>,
    service_name: &str,
) -> tddy_service_interface::token_minting::SessionTokenAuthenticator {
    match user_resolver {
        Some(resolver) => mapped_login_authenticator(resolver, config.users.clone(), service_name),
        // A daemon that can verify nothing admits nobody; `session_token_authenticator` says so
        // at startup.
        None => crate::auth::session_token_authenticator(None, service_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signing_key::{DaemonSigningKey, SIGNING_KEY_FILE};
    use tddy_daemon_auth_session_tokens::{SessionTokens, StandaloneKeyDirectory};
    use tddy_daemon_kernel_config::UserMapping;

    /// A resolver over a key of its own, as the daemon's wiring layer would hold.
    fn a_resolver() -> (SessionUserResolver, DaemonSigningKey, tempfile::TempDir) {
        let home = tempfile::tempdir().unwrap();
        let key = DaemonSigningKey::load_or_generate_on(
            &tddy_fs_testing::DiskFs,
            &home.path().join(SIGNING_KEY_FILE),
        )
        .unwrap();
        let tokens = SessionTokens::new(key.signer(), Arc::new(StandaloneKeyDirectory));
        let resolver = tokens.login_resolver();
        (resolver, key, home)
    }

    fn a_token_for(key: &DaemonSigningKey, login: &str) -> String {
        key.signer().mint_access(&tddy_github_api::api::GitHubUser {
            id: 1,
            login: login.to_string(),
            avatar_url: String::new(),
            name: login.to_string(),
        })
    }

    fn a_users_map(rows: &[(&str, &str)]) -> LiveUsers {
        LiveUsers::new(
            rows.iter()
                .map(|(github_user, os_user)| UserMapping {
                    github_user: github_user.to_string(),
                    os_user: os_user.to_string(),
                })
                .collect(),
        )
    }

    #[test]
    fn admits_a_verified_login_the_users_file_maps() {
        // Given a resolver and a `users:` map holding the operator's row
        let (resolver, key, _home) = a_resolver();
        let users = a_users_map(&[("operator", "operator-os")]);
        let admits = mapped_login_authenticator(&resolver, users, "a gated service");

        // When the operator's own token is presented
        let admitted = admits(&a_token_for(&key, "operator"));

        // Then the caller is admitted
        assert!(admitted, "a mapped login must be admitted");
    }

    #[test]
    fn refuses_a_verified_login_the_users_file_does_not_map() {
        // Given a resolver and a `users:` map that holds somebody else
        let (resolver, key, _home) = a_resolver();
        let users = a_users_map(&[("operator", "operator-os")]);
        let admits = mapped_login_authenticator(&resolver, users, "a gated service");

        // When a token for a login GitHub vouched for but nobody mapped is presented
        let admitted = admits(&a_token_for(&key, "stranger"));

        // Then the caller is refused — verifying the token is not enough to act for a user here
        assert!(!admitted, "an unmapped login must be refused");
    }

    #[test]
    fn admits_nobody_when_the_users_file_maps_nobody() {
        // Given a resolver over an empty `users:` map
        let (resolver, key, _home) = a_resolver();
        let users = a_users_map(&[]);
        let admits = mapped_login_authenticator(&resolver, users, "a gated service");

        // When any caller presents a token
        let admitted = admits(&a_token_for(&key, "operator"));

        // Then nobody is admitted — there is no default OS user to fall back on
        assert!(!admitted, "an empty users: map must admit nobody");
    }

    #[test]
    fn refuses_a_token_the_daemon_cannot_verify_even_when_the_login_would_map() {
        // Given a resolver over a mapped `users:` map, and a token signed by another daemon's key
        let (resolver, _key, _home) = a_resolver();
        let stranger_home = tempfile::tempdir().unwrap();
        let stranger = DaemonSigningKey::load_or_generate_on(
            &tddy_fs_testing::DiskFs,
            &stranger_home.path().join(SIGNING_KEY_FILE),
        )
        .unwrap();
        let users = a_users_map(&[("operator", "operator-os")]);
        let admits = mapped_login_authenticator(&resolver, users, "a gated service");

        // When that forged token is presented
        let admitted = admits(&a_token_for(&stranger, "operator"));

        // Then it is refused: the mapped row is only consulted for a token the daemon verifies
        assert!(!admitted, "an unverifiable token must be refused");
    }
}
