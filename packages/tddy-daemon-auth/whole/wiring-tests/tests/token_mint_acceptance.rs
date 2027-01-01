//! `auth.LiveKitTokenService` and `token.TokenService` as `tddy-daemon-auth` builds them, over the
//! minter the daemon wires from its `livekit:` block: who is admitted, and what a minted room token
//! grants.

use std::sync::Arc;

use tddy_daemon_auth::auth::{
    build_auth_entries, build_token_service_entry, LiveKitTokenServiceImpl, MINTED_IDENTITY_PREFIX,
};
use tddy_daemon_auth::session_identity::build_session_identity;
use tddy_daemon_auth::signing_key::{signing_key_path, DaemonSigningKey, SIGNING_KEY_FILE};
use tddy_daemon_auth_session_tokens::StandaloneKeyDirectory;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_rpc::{Request, ServiceEntry, Status};
use tddy_service::proto::auth::{
    LiveKitTokenService as LiveKitTokenServiceTrait, MintLiveKitTokenRequest,
    MintLiveKitTokenResponse,
};
use tddy_service::proto::token::{GenerateTokenRequest, GenerateTokenResponse};

/// The key the daemon described by `config` signs with — the very file `build_auth_entries`
/// loads, so a token minted with it is one that daemon issued.
fn the_daemons_key(config: &DaemonConfig) -> DaemonSigningKey {
    DaemonSigningKey::load_or_generate_on(
        &tddy_fs_testing::DiskFs,
        &signing_key_path(config).expect("the test config names an auth_storage"),
    )
    .expect("a daemon's signing key loads")
}

/// Another daemon, with an identity this one has never been told about.
fn a_stranger_daemon() -> (DaemonSigningKey, tempfile::TempDir) {
    let home = tempfile::tempdir().unwrap();
    let key = DaemonSigningKey::load_or_generate_on(
        &tddy_fs_testing::DiskFs,
        &home.path().join(SIGNING_KEY_FILE),
    )
    .expect("a stranger generates a keypair");
    (key, home)
}

fn a_github_user(login: &str) -> tddy_github::GitHubUser {
    tddy_github::GitHubUser {
        id: 1,
        login: login.to_string(),
        avatar_url: String::new(),
        name: login.to_string(),
    }
}

// -------------------------------------------------------------------------
// `auth.LiveKitTokenService` — the daemon mints the room JWT so no client ever holds
// `livekit.api_secret`, with which it could mint itself into any room as anybody.
// -------------------------------------------------------------------------

/// The LiveKit API secret the deployment's rooms trust. It signs room JWTs and nothing else —
/// session tokens are signed with each daemon's own key.
const LIVEKIT_API_SECRET: &str = "shared-secret";

const COMMON_ROOM: &str = "tddy-lobby";

/// A daemon with GitHub auth, one mapped operator, an identity of its own, and `livekit_yaml`
/// appended verbatim.
fn a_daemon(livekit_yaml: &str) -> (DaemonConfig, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let yaml = format!(
        "github:\n  stub: true\nauth_storage: \"{}\"\n{livekit_yaml}",
        dir.path().join("auth").display()
    );
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        "- github_user: \"operator\"\n  os_user: \"operator-os\"\n",
    )
    .unwrap();
    (
        DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap(),
        dir,
    )
}

/// A daemon whose LiveKit is fully configured and whose common room is `tddy-lobby`.
fn a_daemon_serving_a_common_room() -> (DaemonConfig, tempfile::TempDir) {
    a_daemon(&format!(
        "livekit:\n  enabled: true\n  url: \"ws://livekit.internal:7880\"\n  api_key: \"devkey\"\n  \
         api_secret: \"{LIVEKIT_API_SECRET}\"\n  common_room: \"{COMMON_ROOM}\"\n"
    ))
}

/// The same deployment with the operator's switch off. Every credential is still there — which
/// is exactly what makes it a different daemon from an unconfigured one.
fn a_daemon_with_its_common_room_switched_off() -> (DaemonConfig, tempfile::TempDir) {
    a_daemon(&format!(
        "livekit:\n  enabled: false\n  url: \"ws://livekit.internal:7880\"\n  api_key: \"devkey\"\n  \
         api_secret: \"{LIVEKIT_API_SECRET}\"\n  common_room: \"{COMMON_ROOM}\"\n"
    ))
}

/// The mint, wired to the same resolver every other token-gated RPC uses.
fn a_mint(config: &DaemonConfig) -> LiveKitTokenServiceImpl {
    let user_resolver = build_auth_entries(
        config,
        "127.0.0.1",
        0,
        tddy_fs_testing::disk_fs(),
        &tddy_github::RealGitHubAuthPort,
    )
    .expect("auth should build")
    .user_resolver
    .expect("auth should produce a resolver");
    LiveKitTokenServiceImpl::new(
        user_resolver,
        Arc::new(config.clone()),
        tddy_daemon_livekit::room_tokens::room_token_minter(config.livekit.as_ref()),
    )
}

/// An access token for `login`, issued by the daemon `config` describes.
fn an_access_token_for(config: &DaemonConfig, login: &str) -> String {
    the_daemons_key(config)
        .signer()
        .mint_access(&a_github_user(login))
}

async fn mint_with(
    service: &LiveKitTokenServiceImpl,
    session_token: &str,
) -> Result<MintLiveKitTokenResponse, Status> {
    service
        .mint_live_kit_token(Request::direct(MintLiveKitTokenRequest {
            session_token: session_token.to_string(),
        }))
        .await
        .map(|response| response.into_inner())
}

/// The claims LiveKit itself will read out of a minted JWT. Asserting on the response fields
/// alone would not prove what the *token* grants, which is the whole security property.
fn jwt_claims(token: &str) -> serde_json::Value {
    use base64::Engine as _;
    let payload = token.split('.').nth(1).expect("a JWT has three parts");
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .expect("the JWT payload must be base64url");
    serde_json::from_slice(&decoded).expect("the JWT payload must be JSON")
}

#[tokio::test]
async fn mints_a_room_token_for_a_caller_holding_a_valid_access_token() {
    // Given a daemon serving a common room, and an operator's access token
    let (config, _dir) = a_daemon_serving_a_common_room();

    // When
    let minted = mint_with(&a_mint(&config), &an_access_token_for(&config, "operator"))
        .await
        .expect("a mapped operator must be able to mint");

    // Then the client is told everything it needs to join, and holds no API secret
    assert_eq!(minted.room, COMMON_ROOM);
    assert_eq!(minted.url, "ws://livekit.internal:7880");
    assert_eq!(minted.ttl_seconds, 3600);
}

#[tokio::test]
async fn grants_only_the_daemons_own_common_room_because_the_caller_names_no_room() {
    // Given a daemon whose common room is `tddy-lobby`
    let (config, _dir) = a_daemon_serving_a_common_room();

    // When
    let minted = mint_with(&a_mint(&config), &an_access_token_for(&config, "operator"))
        .await
        .expect("must mint");

    // Then the grant inside the JWT names that room — there is no request field a caller
    // could use to be admitted anywhere else
    assert_eq!(jwt_claims(&minted.token)["video"]["room"], COMMON_ROOM);
}

#[tokio::test]
async fn mints_an_identity_a_caller_cannot_choose_so_no_client_can_join_as_a_daemon() {
    // Given a daemon serving a common room
    let (config, _dir) = a_daemon_serving_a_common_room();

    // When
    let minted = mint_with(&a_mint(&config), &an_access_token_for(&config, "operator"))
        .await
        .expect("must mint");

    // Then the identity the token carries is server-generated and prefixed. `daemon-<id>`
    // addresses a daemon's RPC-serving participant; a client admitted under that identity
    // would be sent other participants' calls.
    let identity = jwt_claims(&minted.token)["sub"]
        .as_str()
        .expect("a livekit JWT carries its identity in `sub`")
        .to_string();
    assert!(
        identity.starts_with(MINTED_IDENTITY_PREFIX),
        "expected a {MINTED_IDENTITY_PREFIX}* identity, got: {identity}"
    );
}

#[tokio::test]
async fn mints_a_distinct_identity_per_call_so_concurrent_git_commands_do_not_evict_each_other() {
    // Given two callers presenting the same operator's token
    let (config, _dir) = a_daemon_serving_a_common_room();
    let mint = a_mint(&config);
    let token = an_access_token_for(&config, "operator");

    // When
    let first = mint_with(&mint, &token).await.expect("must mint");
    let second = mint_with(&mint, &token).await.expect("must mint");

    // Then
    assert_ne!(
        jwt_claims(&first.token)["sub"],
        jwt_claims(&second.token)["sub"]
    );
}

#[tokio::test]
async fn hands_back_the_public_livekit_url_when_one_is_configured() {
    // Given a daemon whose own LiveKit address is in-cluster and unreachable from a client
    let (config, _dir) = a_daemon(&format!(
        "livekit:\n  enabled: true\n  url: \"ws://127.0.0.1:7880\"\n  \
         public_url: \"wss://livekit.example:443\"\n  api_key: \"devkey\"\n  \
         api_secret: \"{LIVEKIT_API_SECRET}\"\n  common_room: \"{COMMON_ROOM}\"\n"
    ));

    // When
    let minted = mint_with(&a_mint(&config), &an_access_token_for(&config, "operator"))
        .await
        .expect("must mint");

    // Then
    assert_eq!(minted.url, "wss://livekit.example:443");
}

#[tokio::test]
async fn refuses_a_session_token_signed_by_a_daemon_it_has_never_heard_of() {
    // Given a token minted by a key this daemon has no record of
    let (config, _dir) = a_daemon_serving_a_common_room();
    let (stranger, _home) = a_stranger_daemon();
    let forged = stranger.signer().mint_access(&a_github_user("operator"));

    // When
    let refusal = mint_with(&a_mint(&config), &forged)
        .await
        .expect_err("a forged token must mint nothing");

    // Then
    assert_eq!(refusal.code, tddy_rpc::Code::Unauthenticated);
}

#[tokio::test]
async fn refuses_a_refresh_kind_token_because_it_is_not_an_rpc_credential() {
    // Given the 7-day refresh token, presented where an access token belongs
    let (config, _dir) = a_daemon_serving_a_common_room();
    let refresh = the_daemons_key(&config)
        .signer()
        .mint_refresh(&a_github_user("operator"));

    // When
    let refusal = mint_with(&a_mint(&config), &refresh)
        .await
        .expect_err("a refresh token must mint nothing");

    // Then
    assert_eq!(refusal.code, tddy_rpc::Code::Unauthenticated);
}

#[tokio::test]
async fn refuses_a_login_this_daemon_maps_to_no_os_user() {
    // Given a validly signed token for a GitHub login absent from `users:`
    let (config, _dir) = a_daemon_serving_a_common_room();

    // When
    let refusal = mint_with(
        &a_mint(&config),
        &an_access_token_for(&config, "a-stranger"),
    )
    .await
    .expect_err("an unmapped login must mint nothing");

    // Then it is refused by name — the login authenticated, it is just not served here
    assert_eq!(refusal.code, tddy_rpc::Code::PermissionDenied);
    assert!(
        refusal.message.contains("a-stranger"),
        "the refusal must name the login, got: {}",
        refusal.message
    );
}

#[tokio::test]
async fn refuses_to_mint_when_the_daemon_has_no_common_room_configured() {
    // Given a daemon with a LiveKit api_secret but no LiveKit endpoint or room
    let (config, _dir) = a_daemon(&format!(
        "livekit:\n  api_secret: \"{LIVEKIT_API_SECRET}\"\n"
    ));

    // When
    let refusal = mint_with(&a_mint(&config), &an_access_token_for(&config, "operator"))
        .await
        .expect_err("an unconfigured daemon must mint nothing");

    // Then the misconfiguration is reported rather than a token issued for some default room
    assert_eq!(refusal.code, tddy_rpc::Code::FailedPrecondition);
}

// -------------------------------------------------------------------------
// `token.TokenService` — the room/identity-choosing mint the web UI uses. On the daemon it is
// reachable by anything that can reach `/rpc`, so it carries the same session-token gate as
// every other daemon RPC.
// -------------------------------------------------------------------------

/// The daemon's own registration of the mint, wired to the same resolver every other
/// token-gated RPC uses.
fn a_registered_mint(config: &DaemonConfig) -> ServiceEntry {
    let user_resolver = build_auth_entries(
        config,
        "127.0.0.1",
        0,
        tddy_fs_testing::disk_fs(),
        &tddy_github::RealGitHubAuthPort,
    )
    .expect("auth should build")
    .user_resolver;
    build_token_service_entry(
        config,
        user_resolver.as_ref(),
        tddy_daemon_livekit::room_tokens::room_token_minter(config.livekit.as_ref()),
        tddy_service::TokenServiceImpl::authenticated,
    )
    .expect("a daemon with livekit credentials should register the mint")
}

/// A request the web UI would send: a room, a `web-*` identity, and a credential.
fn a_generate_request(session_token: &str) -> GenerateTokenRequest {
    GenerateTokenRequest {
        room: COMMON_ROOM.to_string(),
        identity: "web-operator".to_string(),
        session_token: session_token.to_string(),
    }
}

/// Drive the registered entry the way Connect-HTTP and the common room both do — through the
/// bridge, so the test proves what is actually *served*, not what a hand-built impl would do.
async fn generate_through(
    entry: ServiceEntry,
    request: GenerateTokenRequest,
) -> Result<GenerateTokenResponse, Status> {
    use prost::Message as _;
    let bridge = tddy_rpc::RpcBridge::new(tddy_rpc::MultiRpcService::new(vec![entry]));
    let message = tddy_rpc::RpcMessage {
        payload: request.encode_to_vec(),
        metadata: tddy_rpc::RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    };
    let body = bridge
        .handle_messages("token.TokenService", "GenerateToken", &[message])
        .await?;
    match body {
        tddy_rpc::ResponseBody::Complete(chunks) => {
            Ok(GenerateTokenResponse::decode(&chunks[0][..]).expect("a unary response decodes"))
        }
        _ => panic!("GenerateToken is unary"),
    }
}

#[tokio::test]
async fn mints_a_room_token_for_a_caller_holding_a_valid_access_token_on_the_daemons_mint() {
    // Given a daemon serving a common room, and an operator's access token
    let (config, _dir) = a_daemon_serving_a_common_room();

    // When
    let minted = generate_through(
        a_registered_mint(&config),
        a_generate_request(&an_access_token_for(&config, "operator")),
    )
    .await
    .expect("an authenticated caller must be able to mint");

    // Then the JWT admits it to the room and identity it asked for
    assert_eq!(jwt_claims(&minted.token)["video"]["room"], COMMON_ROOM);
    assert_eq!(jwt_claims(&minted.token)["sub"], "web-operator");
}

#[tokio::test]
async fn refuses_an_anonymous_caller_of_the_daemons_mint() {
    // Given a request carrying no credential — what every caller sent before this gate existed
    let (config, _dir) = a_daemon_serving_a_common_room();

    // When
    let refusal = generate_through(a_registered_mint(&config), a_generate_request(""))
        .await
        .expect_err("reaching /rpc must not be enough to mint a livekit token");

    // Then
    assert_eq!(refusal.code, tddy_rpc::Code::Unauthenticated);
}

#[tokio::test]
async fn refuses_a_daemons_mint_caller_whose_token_was_signed_by_an_unknown_daemon() {
    // Given a token minted by a key this daemon has no record of
    let (config, _dir) = a_daemon_serving_a_common_room();
    let (stranger, _home) = a_stranger_daemon();
    let forged = stranger.signer().mint_access(&a_github_user("operator"));

    // When
    let refusal = generate_through(a_registered_mint(&config), a_generate_request(&forged))
        .await
        .expect_err("a forged token must mint nothing");

    // Then
    assert_eq!(refusal.code, tddy_rpc::Code::Unauthenticated);
}

#[tokio::test]
async fn refuses_a_refresh_kind_token_on_the_daemons_mint() {
    // Given the 7-day refresh token, presented where an access token belongs
    let (config, _dir) = a_daemon_serving_a_common_room();
    let refresh = the_daemons_key(&config)
        .signer()
        .mint_refresh(&a_github_user("operator"));

    // When
    let refusal = generate_through(a_registered_mint(&config), a_generate_request(&refresh))
        .await
        .expect_err("a refresh token must mint nothing");

    // Then the mint uses the very resolver that gates every other daemon RPC, so the two
    // cannot drift apart
    assert_eq!(refusal.code, tddy_rpc::Code::Unauthenticated);
}

#[tokio::test]
async fn refuses_to_mint_a_daemon_rpc_identity_for_an_authenticated_operator() {
    // Given an operator who authenticates, asking for the identity this very daemon serves
    // its RPC on - the reserved prefix composed with the daemon's instance id, the shape
    // `peer_forwarding::daemon_rpc_identity` builds
    let (config, _dir) = a_daemon_serving_a_common_room();
    let request = GenerateTokenRequest {
        identity: format!("{}udoo", tddy_service::RESERVED_DAEMON_IDENTITY_PREFIX),
        ..a_generate_request(&an_access_token_for(&config, "operator"))
    };

    // When
    let refusal = generate_through(a_registered_mint(&config), request)
        .await
        .expect_err("no caller may be admitted under a daemon's RPC identity");

    // Then — a participant under that identity is handed other participants' calls
    assert_eq!(refusal.code, tddy_rpc::Code::PermissionDenied);
}

#[tokio::test]
async fn refuses_every_caller_of_the_mint_when_the_daemon_can_verify_no_session_token() {
    // Given a daemon with LiveKit credentials but no GitHub auth, so nothing on it can
    // authenticate a caller
    let (config, _dir) = a_daemon(&format!(
        "livekit:\n  enabled: true\n  url: \"ws://livekit.internal:7880\"\n  \
         api_key: \"devkey\"\n  api_secret: \"{LIVEKIT_API_SECRET}\"\n  \
         common_room: \"{COMMON_ROOM}\"\n"
    ));
    let entry = build_token_service_entry(
        &config,
        None,
        tddy_daemon_livekit::room_tokens::room_token_minter(config.livekit.as_ref()),
        tddy_service::TokenServiceImpl::authenticated,
    )
    .expect("livekit credentials alone should still register the mint");

    // When a caller presents a token that would verify on an authenticated daemon
    let refusal = generate_through(
        entry,
        a_generate_request(&an_access_token_for(&config, "operator")),
    )
    .await
    .expect_err("a daemon that can verify nothing must admit nobody");

    // Then it is closed rather than open — an unverifiable deployment mints nothing
    assert_eq!(refusal.code, tddy_rpc::Code::Unauthenticated);
}

#[test]
fn registers_no_mint_when_the_daemon_holds_no_livekit_api_credentials() {
    // Given a daemon with a LiveKit api_secret but no api_key
    let (config, _dir) = a_daemon(&format!(
        "livekit:\n  api_secret: \"{LIVEKIT_API_SECRET}\"\n"
    ));

    // When
    let entry = build_token_service_entry(
        &config,
        None,
        tddy_daemon_livekit::room_tokens::room_token_minter(config.livekit.as_ref()),
        tddy_service::TokenServiceImpl::authenticated,
    );

    // Then there is nothing to mint with, so nothing is served
    assert!(
        entry.is_none(),
        "a daemon with no api_key must serve no mint"
    );
}

#[test]
fn serves_the_mint_alongside_the_oauth_surface_so_both_transports_carry_it() {
    // Given a daemon serving a common room: its session identity, and GitHub sign-in over it
    let (config, _dir) = a_daemon_serving_a_common_room();

    // When both halves of the roster are built — the session identity the daemon holds
    // whether or not `github:` is set, and the sign-in surface that block turns on
    let session = build_session_identity(
        &config,
        Arc::new(StandaloneKeyDirectory),
        tddy_daemon_livekit::room_tokens::room_token_minter(config.livekit.as_ref()),
        &tddy_fs_testing::DiskFs,
    )
    .expect("the session identity builds");
    let sign_in = build_auth_entries(
        &config,
        "127.0.0.1",
        0,
        tddy_fs_testing::disk_fs(),
        &tddy_github::RealGitHubAuthPort,
    )
    .expect("auth should build")
    .entries;

    // Then both services are registered — the roster is the session identity's entries and
    // the sign-in entries concatenated, and that one list feeds Connect-HTTP, the local
    // socket and the common room alike
    let names: Vec<&str> = session
        .entries
        .iter()
        .chain(sign_in.iter())
        .map(|e| e.name)
        .collect();
    assert_eq!(names, vec!["auth.LiveKitTokenService", "auth.AuthService"]);
}

#[tokio::test]
async fn refuses_to_mint_a_common_room_token_when_the_common_room_is_switched_off() {
    // Given a daemon whose common room the operator switched off
    let (config, _dir) = a_daemon_with_its_common_room_switched_off();

    // When an authenticated operator asks for a room token
    let refusal = mint_with(&a_mint(&config), &an_access_token_for(&config, "operator"))
        .await
        .expect_err("a daemon told not to join its common room must mint no way in");

    // Then it is refused. A minted token is an invitation into a room this daemon is not in —
    // and the client that got one would hold a live LiveKit connection the operator switched off.
    assert_eq!(refusal.code, tddy_rpc::Code::FailedPrecondition);
}

#[tokio::test]
async fn tells_an_anonymous_caller_of_the_web_mint_nothing_about_which_rooms_are_switched_off() {
    // Given a daemon whose common room is switched off, and a caller presenting no token
    let (config, _dir) = a_daemon_with_its_common_room_switched_off();
    let request = GenerateTokenRequest {
        session_token: String::new(),
        ..a_generate_request("")
    };

    // When it asks for a token naming that common room
    let refusal = generate_through(a_registered_mint(&config), request)
        .await
        .expect_err("an anonymous caller must be admitted nowhere");

    // Then it is told it is nobody — not which of this daemon's rooms are switched off. The
    // switch answers only callers who would otherwise be admitted, so a refusal never doubles
    // as an inventory of the deployment.
    assert_eq!(refusal.code, tddy_rpc::Code::Unauthenticated);
}

#[tokio::test]
async fn refuses_a_common_room_token_from_the_web_mint_when_the_room_is_switched_off() {
    // Given the same daemon, and the mint the web UI uses
    let (config, _dir) = a_daemon_with_its_common_room_switched_off();

    // When the web UI asks for a token naming that common room
    let refusal = generate_through(
        a_registered_mint(&config),
        a_generate_request(&an_access_token_for(&config, "operator")),
    )
    .await
    .expect_err("the web mint must not admit a caller to a switched-off common room");

    // Then it is refused too — `MintLiveKitToken` is not the only way in, so gating one of the
    // two would leave the other serving the room the daemon is not in
    assert_eq!(refusal.code, tddy_rpc::Code::FailedPrecondition);
}

#[tokio::test]
async fn still_mints_a_session_room_token_when_the_common_room_is_switched_off() {
    // Given the same daemon, and a request for a *session* room rather than the common one
    let (config, _dir) = a_daemon_with_its_common_room_switched_off();
    let request = GenerateTokenRequest {
        room: "session-abc123".to_string(),
        ..a_generate_request(&an_access_token_for(&config, "operator"))
    };

    // When the web UI asks for it
    let minted = generate_through(a_registered_mint(&config), request)
        .await
        .expect("a session room is not governed by the common-room switch");

    // Then it is minted. The switch turns off the common room, not LiveKit itself: per-session
    // rooms and screen sharing read the same block for their own purposes and keep working.
    assert!(
        !minted.token.is_empty(),
        "a session room token must still be issued"
    );
}
