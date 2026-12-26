//! What a `--web-port` server serves beside the session: its argument checks, its auth service and
//! the client configuration it hands the browser.

use super::*;

/// Validate LiveKit args: mutual exclusivity of token vs key/secret, and completeness.
pub(super) fn validate_livekit_args(args: &Args) -> anyhow::Result<()> {
    let has_token = args.livekit_token.is_some();
    let has_key_secret = args.livekit_api_key.is_some() && args.livekit_api_secret.is_some();

    if has_token && has_key_secret {
        anyhow::bail!(
            "--livekit-token and --livekit-api-key/--livekit-api-secret are mutually exclusive"
        );
    }

    let has_any_livekit = args.livekit_url.is_some()
        || args.livekit_token.is_some()
        || args.livekit_api_key.is_some()
        || args.livekit_api_secret.is_some()
        || args.livekit_room.is_some()
        || args.livekit_identity.is_some();

    let livekit_complete = args.livekit_url.is_some()
        && (has_token || has_key_secret)
        && args.livekit_room.is_some()
        && args.livekit_identity.is_some();

    if has_any_livekit && !livekit_complete {
        anyhow::bail!(
            "LiveKit requires all of: --livekit-url, (--livekit-token OR --livekit-api-key + --livekit-api-secret), --livekit-room, --livekit-identity"
        );
    }

    Ok(())
}

/// Validate that --web-port and --web-bundle-path are both present or both absent.
pub(super) fn validate_web_args(args: &Args) -> anyhow::Result<()> {
    match (&args.web_port, &args.web_bundle_path) {
        (Some(_), None) => anyhow::bail!("--web-port requires --web-bundle-path"),
        (None, Some(_)) => anyhow::bail!("--web-bundle-path requires --web-port"),
        _ => Ok(()),
    }
}

/// Which GitHub provider these CLI args make the standalone web server register — the one
/// decision both [`build_auth_service_entry`] and [`build_client_config`] read, so the `auth_flow`
/// served at `/api/config` can never differ from the provider actually serving sign-in.
///
/// Both kinds serve the redirect flow: this server has no public (device-flow) provider — a client
/// id without a secret registers nothing.
enum StandaloneAuthProvider<'a> {
    /// `--github-stub`, or non-empty `--github-stub-codes`.
    Stub,
    /// `--github-client-id` and `--github-client-secret`.
    Confidential { client_id: &'a str, secret: &'a str },
}

/// `None` is a set of args that registers no `auth.AuthService`.
fn standalone_auth_provider(args: &Args) -> Option<StandaloneAuthProvider<'_>> {
    // `--github-stub-codes` only makes sense with the stub provider; treat non-empty codes as stub
    // mode so test harnesses still get AuthService if the boolean flag is omitted or dropped.
    let stub_mode = args.github_stub
        || args
            .github_stub_codes
            .as_ref()
            .is_some_and(|s| !s.trim().is_empty());
    if stub_mode {
        return Some(StandaloneAuthProvider::Stub);
    }
    match (&args.github_client_id, &args.github_client_secret) {
        (Some(client_id), Some(secret)) => {
            Some(StandaloneAuthProvider::Confidential { client_id, secret })
        }
        _ => None,
    }
}

/// Build an optional AuthService RPC entry based on CLI args.
pub(super) fn build_auth_service_entry(args: &Args) -> Option<tddy_rpc::ServiceEntry> {
    match standalone_auth_provider(args)? {
        StandaloneAuthProvider::Stub => {
            let client_id = args.github_client_id.as_deref().unwrap_or("stub-client-id");
            // In stub mode with a web server, return a callback URL on the same origin
            // so the browser stays on the same domain (no cross-origin redirect to github.com).
            // Use web_public_url if set, otherwise derive from host+port.
            let stub = if let Some(ref public_url) = args.web_public_url {
                let callback_url = auth_callback_on(public_url);
                tddy_github::StubGitHubProvider::new_with_callback(&callback_url, client_id)
            } else if let Some(port) = args.web_port {
                let host = args.web_host.as_deref().unwrap_or("127.0.0.1");
                let callback_url = format!("http://{}:{}/auth/callback", host, port);
                tddy_github::StubGitHubProvider::new_with_callback(&callback_url, client_id)
            } else {
                tddy_github::StubGitHubProvider::new("https://github.com", client_id)
            };
            if let Some(ref codes) = args.github_stub_codes {
                stub.register_code_mappings(codes);
            }
            Some(auth_service_entry_for(stub))
        }
        StandaloneAuthProvider::Confidential { client_id, secret } => {
            let redirect_uri = match (&args.github_redirect_uri, &args.web_public_url) {
                (Some(redirect_uri), _) => redirect_uri.clone(),
                (None, Some(public_url)) => auth_callback_on(public_url),
                (None, None) => format!(
                    "http://localhost:{}/auth/callback",
                    args.web_port.unwrap_or(8080)
                ),
            };
            let real = tddy_github::RealGitHubProvider::new(client_id, secret, &redirect_uri);
            Some(auth_service_entry_for(real))
        }
    }
}

/// The OAuth callback on the web server published at `public_url`.
fn auth_callback_on(public_url: &str) -> String {
    format!("{}/auth/callback", public_url.trim_end_matches('/'))
}

/// `provider` served as this process's `auth.AuthService`.
fn auth_service_entry_for<P: tddy_github::GitHubOAuthProvider>(
    provider: P,
) -> tddy_rpc::ServiceEntry {
    let auth_service_impl = tddy_github::AuthServiceImpl::new(provider);
    let auth_server = tddy_service::AuthServiceServer::new(auth_service_impl);
    tddy_rpc::ServiceEntry {
        name: "auth.AuthService",
        service: std::sync::Arc::new(auth_server) as std::sync::Arc<dyn tddy_rpc::RpcService>,
    }
}

/// Build client config for the web frontend (served at /api/config).
pub(super) fn build_client_config(args: &Args) -> crate::web_server::ClientConfig {
    crate::web_server::ClientConfig {
        livekit_url: args
            .livekit_public_url
            .clone()
            .or_else(|| args.livekit_url.clone()),
        livekit_room: args.livekit_room.clone(),
        common_room: None,
        daemon_mode: None,
        allowed_agents: vec![],
        // The standalone tddy-coder web server has no daemon DEBUG mask; daemon sets this (server.rs).
        debug: None,
        // The standalone tddy-coder web server is not a tddy-daemon common-room participant.
        daemon_instance_id: None,
        // …and has no common-room switch to report the state of.
        livekit_enabled: None,
        // The standalone web server provisions no `--workspace-tools` jail, so it advertises no
        // sandboxed-codebase placement: the key is left off the wire entirely.
        sandboxed_codebase: None,
        // Exactly the flow `build_auth_service_entry` registers: both of this server's providers
        // serve the redirect flow, and no provider means no sign-in configured.
        auth_flow: standalone_auth_provider(args).map(|_| "redirect".to_string()),
    }
}
