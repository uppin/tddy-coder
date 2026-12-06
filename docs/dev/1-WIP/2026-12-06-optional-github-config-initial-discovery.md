# Initial Discovery: Optional `github:` config for headless daemons

**Changeset**: [2026-12-06-optional-github-config.md](./2026-12-06-optional-github-config.md)
**Date**: 2026-12-06
**Passes**: 1

## Combined Conclusions

- **The session-token signing key is not derived from GitHub.** Every daemon's key is its own Ed25519
  keypair, `signing_key.pem` in `auth_storage` or in `<tddy_data_dir>/auth`. It is generated on first
  boot by `tddy_daemon_auth::load_signing_key`. The only link to GitHub is a **gate**:
  `runtime/identity.rs` `Keys::resolve` loads the key only `match &auth_config.github { Some(_) => … }`.
  `build_auth_entries` / `build_auth_entries_admitting` return `AuthBuildResult::unauthenticated()`
  with no `github:` block, so `user_resolver`, `session_tokens` and `advertised_signing_key` are all
  `None`.
- **One gate decides the whole session surface.** `BuildContext::mount_session_services`
  (`runtime/mount.rs:117`) `let … else { return Ok(()) }` on those three values. That early return
  skips peer discovery (`join_peer_discovery`), the session host, every session and family entry, the
  local socket, the local-token mint and the accounts entry.
- **What the key signs today, and who verifies it:**
  | Signs | Where | Verified by |
  |---|---|---|
  | Browser access and refresh tokens after a GitHub login (`ExchangeCode` / `PollDeviceLogin`) | `tddy-github` `AuthServiceImpl`, via `provider_auth_entry` | this daemon, and every peer that has learned its key from the common room (`CommonRoomKeyDirectory`) |
  | Local-socket tokens (`MintLocalToken`, SO_PEERCRED uid → `users.yaml` row → login) | `tddy-daemon-kernel::local_token_tonic_adapter`, `mount_socket.rs` | the same |
  | The `local_token` RPC entry | `mount_entries.rs` `build_local_token_entry` | the same |
  | Coding agents' tool credentials (`mint_agent_session_token` from the caller's verified token) | `tddy-session-split::coding_agent_wiring::CodingAgentToolHost::tool_server` | this daemon, over the agent-tool socket, and any peer the agent's calls reach |
  | Agent token renewal | `tddy-daemon-auth::agent_token_renewal`, `tddy-daemon-rpc::exec_tool::agent_token_renewal` | the same |
  | `#keyring` 6/9 credential-sync journal signatures | `mount_accounts.rs` → `credential_sync::build(daemon_signing_key…)` | peers (plus the group secret) |
- **A headless session needs a local signer.** `CodingAgentToolHost::tool_server` refuses with
  `failed_precondition: this daemon signs no session tokens … configure github:` when `tokens` is
  `None`. A verify-only daemon could not run a coding agent.
- **A forwarded call already carries the caller's verifiable token.** `CommonRoom::forward_to_peer`
  forwards the encoded request body, `session_token` included. The receiver verifies it against the
  signer's advertised key (`DirectorySessionTokenVerifier::verify_now`), then maps the login to an OS
  user through `users.yaml` (`os_user_for_github`, no default arm).
- **Two gates check only that a token is valid:** `daemon_config.DaemonConfigService` (via
  `Registries::open` → `session_token_authenticator`) and `token.TokenService` (via
  `build_token_service_entry`). Both admit any login whose token verifies, mapped or not. That
  includes logins minted by any peer in the room.
- **Peer discovery is wired straight to LiveKit.** `PeerDiscoveryHandles.room_slot` is a
  `livekit::Room` slot, and `serve_common_room` builds a concrete `DaemonCommonRoomConnector`. The
  `CommonRoomConnector` port exists in `tddy-daemon-livekit::common_room_supervisor` ("what lets its
  lifecycle be driven without a LiveKit server"), but `RuntimeOptions` cannot inject one.
  `tddy-room-testkit::RoomHub` is the in-memory room. It already models participants with
  advertisement metadata, a synced `CommonRoomPeerRegistry`, `HubPeerForwarder` and served services.
  Today's hub suites build `DaemonSessionHost` by hand, never through `runtime::build`.
- **What needs GitHub:** `auth.AuthService` (both sign-in flows), the credential vaults
  (`VaultLifetimes::of(github)`, so none without `github:`), first-login enrolment, the vault-backed
  surfaces (PR status, Coder credentials, the accounts sync engine's publish watch), and the
  dev-vault option.
- **Constraints:** `tddy-daemon` is wiring only (`packages/tddy-daemon/CLAUDE.md`). `mount.rs` is
  over budget (515 lines, open code issue). `common_room_supervisor.rs` and `auth.rs` are also over
  budget. No code issue in the touched crates is claimed.

## Exploration 1: auth gate, signing key, forwarding, test harnesses — 2026-12-06

**Agent**: parent Grep/Read
**Scope**: `tddy-daemon` runtime, `tddy-daemon-auth`, `tddy-daemon-kernel` peer forwarding,
`tddy-daemon-livekit` common-room supervisor, `tddy-session-split` agent wiring,
`tddy-room-testkit`, daemon acceptance suites, `docs/ft/daemon/session-auth.md`,
`docs/ft/daemon/livekit-peer-discovery.md`, the PR #1171 investigation.

### Sequence

1. `git show origin/investigate/rpi-5-not-selectable:docs/dev/todo/2026-12-06-rpi-5-not-selectable-investigation.md`: the evidence and root cause.
2. Read `packages/tddy-daemon/src/runtime/mount.rs`: the early return, `join_peer_discovery`, `open_mount`.
3. Read `packages/tddy-daemon/src/runtime/identity.rs`: where the key is gated.
4. `grep pub fn|struct|trait` in `packages/tddy-daemon-auth/src/*.rs`: the auth surface.
5. Read `packages/tddy-daemon-auth/src/signing_key.rs` (1–130, 300–480): the key, `KeyDirectory`, `SessionTokens`.
6. Read `packages/tddy-daemon-auth/src/auth.rs` (1–300): `build_auth_entries*`, `session_token_authenticator`, `build_token_service_entry`.
7. `grep -rln headless packages/*/src`: what "headless" means here (headless conversation drivers in `tddy-agent-backend`, the launcher's `HeadlessWiring`).
8. Read `packages/tddy-daemon/tests/runtime_signing_identity_acceptance.rs`: the LiveKit-backed advertisement test.
9. Read `packages/tddy-room-client/src/lib.rs` and `packages/tddy-room-testkit/src/lib.rs` (head): the in-memory room.
10. `grep RuntimeOptions` / `DaemonRuntime` in `packages/tddy-daemon/src/runtime.rs`.
11. Read `packages/tddy-daemon/tests/service_registration_acceptance.rs`: the roster assertion shape.
12. Read `packages/tddy-daemon-kernel/src/peer_forwarding.rs` (1–200): what a forward carries.
13. Read `docs/ft/daemon/session-auth.md` (token model, `users.yaml`, security).
14. `grep session_tokens|advertised_signing_key|user_resolver packages/tddy-daemon/src`: consumers.
15. Read `runtime/mount_host.rs` 225–330, `mount_entries.rs` 50–100, `mount_accounts.rs` 85–131, `mount_socket.rs`.
16. Read `packages/tddy-session-lifecycle/src/coding_agent_launcher.rs` 75–240 and `packages/tddy-session-split/src/coding_agent_wiring.rs`.
17. Read `packages/tddy-daemon-kernel/src/local_token_tonic_adapter.rs` and `grep authenticat packages/tddy-daemon/src/daemon_config_service.rs`.
18. Read `packages/tddy-daemon/src/runtime/build_context.rs`.
19. Read `packages/tddy-daemon/tests/multi_host_acceptance.rs` 1–120 (hub harness) and `orchestrator_target_start_acceptance.rs` (in-process `RpcBridge` over `runtime.entries`).
20. Read `packages/tddy-daemon-livekit/src/common_room_supervisor.rs` 115–300: `CommonRoomConnector`, `PeerDiscoveryHandles`, `DaemonCommonRoomConnector`.
21. Read `packages/tddy-daemon/src/runtime/integrations.rs` 1–120 and `tddy-daemon-extensions/src/integration_status.rs` 1–60.
22. `grep os_user_for_github`, `session_user_resolver` (`auth/entry_parts.rs:100`).
23. Read `docs/ft/daemon/livekit-peer-discovery.md` § Trust model.
24. `grep RequestTransport::LiveKit` in `agent_token_renewal.rs`, `notification_relay.rs`, `question_answers.rs`: calls that branch on the room transport.
25. Step 2b scans: `packages/*/docs/code-issues/` for the touched crates, `docs/dev/todo/`.

### Grep / glob

| Tool | Pattern / glob | Path scope | Notable hits |
|------|----------------|------------|--------------|
| Grep | `pub fn\|pub struct\|pub trait\|pub enum` | `packages/tddy-daemon-auth/src/*.rs` | `load_signing_key`, `DaemonSigningKey`, `KeyDirectory`, `StandaloneKeyDirectory`, `SessionTokens`, `build_auth_entries_admitting`, `session_token_authenticator`, `build_token_service_entry`, `build_local_token_entry` |
| Grep | `headless` | `packages/*/src` | `tddy-agent-backend` headless drivers, `tddy-coder/src/headless_from_spec.rs`, the launcher's `HeadlessWiring` |
| Grep | `tddy_room_testkit` | `packages/*/tests`, `src` | `multi_host_acceptance.rs`, `staging_forwarding_acceptance.rs`, `session_attach_cross_host_acceptance.rs`, `relay_e2e_acceptance.rs`, `tddy-daemon-rpc/tests/session_room_exec_tool_acceptance.rs` |
| Grep | `runtime::build` | `packages/tddy-daemon/tests` | 18 suites; `orchestrator_target_start_acceptance.rs` drives `StartSession` over `RpcBridge::new(MultiRpcService::new(runtime.entries))` |
| Grep | `session_tokens\|advertised_signing_key\|user_resolver` | `packages/tddy-daemon/src` | `mount_host.rs:241,284,321`, `mount_entries.rs:58,83`, `mount_accounts.rs:101`, `mount_socket.rs` |
| Grep | `tokens` | `coding_agent_wiring.rs` | `:44` the `failed_precondition` naming `github:` |
| Grep | `authenticat` | `daemon_config_service.rs` | `:79` `if (self.authenticate)(session_token)`: token validity only |
| Grep | `Claimed by` | code-issues of the touched crates | none |
| Grep | `github:\|signing key\|users\.yaml\|peer discovery\|DaemonConfigService\|…` | `docs/dev/todo/` | 14 files; relevant: `2026-09-23-a-learned-peer-signing-key-is-never-revoked.md`, `2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md` (runtime-reconnect TODO), `2026-09-18-desktop-install-configures-no-identity.md` |

### Inspected files

#### `packages/tddy-daemon/src/runtime/mount.rs`

**Why**: the early return the investigation names.

```rust
pub(super) async fn mount_session_services(&mut self) -> anyhow::Result<()> {
    let identity = &mut self.identity;
    let (Some(user_resolver), Some(session_tokens), Some(advertised_signing_key)) = (
        identity.user_resolver.take(),
        identity.session_tokens.take(),
        identity.advertised_signing_key.take(),
    ) else {
        return Ok(());
    };
    let config_arc = Arc::new(self.config.clone());
    self.record_own_host();
    let livekit_discovery = self.join_peer_discovery(&config_arc, advertised_signing_key);
```

#### `packages/tddy-daemon/src/runtime/identity.rs`

**Why**: where the key is gated on `github:`.

```rust
// This daemon's signing identity, loaded — or generated on first boot — only when it has
// someone to authenticate: with no `github:` block nothing here signs or verifies a token.
let signing_key = match &auth_config.github {
    Some(_) => Some(tddy_daemon_auth::load_signing_key(&auth_config)?),
    None => None,
};
…
let auth_result = match &signing_key {
    Some(key) => { /* CommonRoomKeyDirectory or StandaloneKeyDirectory */
        tddy_daemon_auth::build_auth_entries_admitting(auth_config, …, &SessionTokens::new(key, directory), …)? }
    None => tddy_session_lifecycle::auth::build_auth_entries(auth_config, …)?,
};
```

#### `packages/tddy-daemon-auth/src/auth.rs`

**Why**: what the auth build returns without `github:`, and the token-only gates.

```rust
pub fn build_auth_entries_admitting(config, web, tokens, admission, minter) -> anyhow::Result<AuthBuildResult> {
    let Some(github) = &config.github else {
        return Ok(AuthBuildResult::unauthenticated());
    };
    let lifetimes = crate::vault_lifetimes::VaultLifetimes::of(github)?;
    …
    let user_resolver = session_user_resolver(tokens);
    let livekit_token_entry = livekit_token_service_entry(config, minter, &user_resolver);
    Ok(AuthBuildResult { entries: vec![auth_entry, livekit_token_entry], user_resolver: Some(user_resolver), credential_vaults, session_tokens: Some(tokens.clone()) })
}

pub fn session_token_authenticator(user_resolver: Option<&SessionUserResolver>, service_name: &str) -> SessionTokenAuthenticator {
    match user_resolver {
        Some(resolver) => { let resolver = resolver.clone(); Arc::new(move |token: &str| resolver(token).is_some()) }
        None => { log::warn!(… "serving {service_name} with no way to verify a session token — every call will be refused. Configure `github:` to make it usable."); Arc::new(|_: &str| false) }
    }
}
```

#### `packages/tddy-daemon-auth/src/auth/entry_parts.rs`

```rust
pub(super) fn session_user_resolver(tokens: &SessionTokens) -> SessionUserResolver {
    let verifier = Arc::clone(tokens.verifier());
    Arc::new(move |token: &str| verifier.verify_now(token).ok().filter(|c| c.kind == TokenKind::Access).map(|c| c.login))
}
```

#### `packages/tddy-daemon-auth/src/signing_key.rs`

**Why**: whether the key depends on GitHub at all. It does not.

```rust
//! A daemon generates an Ed25519 keypair for itself the first time it boots and keeps it at
//! `<auth dir>/signing_key.pem`, mode `0600` … so a daemon can authenticate its own users with no
//! `livekit.api_secret` configured and no secret shared with anybody.
pub fn load_signing_key(config: &DaemonConfig) -> anyhow::Result<DaemonSigningKey> { … }
pub struct StandaloneKeyDirectory; // "Tddy Desktop's shape, and every daemon's without a common room."
impl DirectorySessionTokenVerifier { pub fn verify_now(&self, token: &str) -> Result<SessionClaims, SessionTokenError> { … } }
```

#### `packages/tddy-session-split/src/coding_agent_wiring.rs`

**Why**: does a headless session need a signer?

```rust
let tokens = self.tokens.as_ref().ok_or_else(|| {
    Status::failed_precondition(
        "this daemon signs no session tokens, so a coding agent's tool calls could not be \
         authenticated: configure `github:` — which gives the daemon its signing identity",
    )
})?;
…
&mint_agent_session_token(tokens, caller_token, session_id)?,
```

#### `packages/tddy-daemon-kernel/src/local_token_tonic_adapter.rs`

```rust
let login = self.config.local_token_login_for_uid(uid, self.uid_to_username.as_ref())
    .ok_or_else(|| tonic::Status::permission_denied(format!("peer uid {uid} is not mapped to a configured user")))?;
let signer = self.signer.as_ref().ok_or_else(|| tonic::Status::failed_precondition("local token minting requires a configured signer"))?;
let session_token = signer.mint_access(&user);
```

#### `packages/tddy-daemon-kernel/src/peer_forwarding.rs`

```rust
pub async fn forward_to_peer(&self, peer_id: &str, service: &str, method: &str, body: Vec<u8>) -> Result<Vec<u8>, tddy_rpc::Status>
// the body is the encoded request, `session_token` field included
```

#### `packages/tddy-daemon-livekit/src/common_room_supervisor.rs`

```rust
#[async_trait]
pub trait CommonRoomConnector: Send + Sync + 'static {
    async fn connect(&self, target: CommonRoomTarget) -> Box<dyn ConnectedCommonRoom>;
}
pub struct PeerDiscoveryHandles {
    pub registry: Arc<CommonRoomPeerRegistry>,
    pub room_slot: Arc<tokio::sync::RwLock<Option<Arc<livekit::Room>>>>,
    pub signing_key: AdvertisedSigningKey,
    pub status: IntegrationReporter,
    pub codebase_watcher: Option<Arc<CodebaseConnectionWatcher>>,
    pub metrics: Option<Arc<DaemonMetrics>>,
    pub open_rooms: Arc<OpenRooms>,
}
```

and in `build_context.rs`:

```rust
self.tasks.common_room = Some(self.registries.common_room.task(Arc::new(
    DaemonCommonRoomConnector::new(self.config.clone(), cloned_entries(&self.identity.rpc_entries),
        self.peer_discovery.take(), self.metrics.clone(), Arc::clone(&self.open_rooms)),
)));
```

#### `packages/tddy-room-testkit/src/lib.rs`

```rust
//! It models the LiveKit adapter's contract … participants join a named room under an identity with
//! metadata, a [`CommonRoomPeerRegistry`] attached to the room stays synced through the same
//! classifier the LiveKit discovery loop feeds, a service served under a participant identity is
//! reachable through [`RoomHub::client`] and through [`HubPeerForwarder`] (addressed at
//! `daemon-{instance_id}`) … forwarded calls arrive with `RequestTransport::LiveKit`.
```

#### `packages/tddy-daemon/tests/orchestrator_target_start_acceptance.rs`

**Why**: an in-process `StartSession` through a built runtime, without LiveKit.

```rust
AStubDaemon { rpc: RpcBridge::new(MultiRpcService::new(runtime.entries)), … }
// StartSessionRequest { session_token, project_id: THIS_PROJECT, session_type: "workspace", .. }
```

#### `docs/ft/daemon/session-auth.md`

**Why**: the token model and the `users.yaml` rule.

> "A login GitHub vouches for is minted a session whether or not it is mapped; each token-gated RPC
> resolves the caller's OS user through the mapping in `users.yaml` … and refuses an unmapped login
> `permission_denied: user not mapped to OS user`. There is no default arm."

### Findings

The signer exists independently of GitHub. Only the gate in `Keys::resolve`, plus the
`AuthBuildResult::unauthenticated()` shortcuts, tie session identity to `github:`. Removing that tie
leaves the token model, the key location and the key directory unchanged. The work is to split
"session identity" (key, verifier, resolver, local mints) from "GitHub sign-in" (`AuthService`,
vaults, enrolment), mount everything that needs only the first, tighten the two token-only gates to
a mapped login, and give `runtime::build` a connector seam so the in-memory hub can prove discovery
end to end.
