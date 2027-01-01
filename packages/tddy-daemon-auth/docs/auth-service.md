# The identity boundary (tddy-daemon-auth)

Who a session token belongs to, and every credential the daemon holds on that person's behalf —
served as four gRPC services and one function, plus the admission a desktop enrols its first login
through and the credential vaults a login's GitHub token is sealed into.

`AuthBuildResult::user_resolver` is the daemon's single identity function. Every other service, in
every other crate, authenticates with a clone of it. That is what makes this crate the identity
boundary in fact and not only in name.

## Where the code lives

| Module | What is in it |
|---|---|
| `auth` | `build_auth_entries_with` (a daemon with a signing identity), `build_auth_entries_admitting` (the same, with a `LoginAdmission`) and `build_auth_entries` (one without); `GitHubAuthFlow` and `github_auth_flow`; the `auth.AuthService` and `auth.LiveKitTokenService` handlers, `session_token_authenticator`, `build_token_service_entry` |
| `auth::entry_parts` | the pieces `build_auth_entries_admitting` assembles: `provider_auth_entry` (the `auth.AuthService` entry for the provider `github_provider_kind` chose), `session_user_resolver` and `livekit_token_service_entry`. `build_auth_entries_admitting` takes the web address as one `(host, port)` value, the redirect fallback both providers derive their callback from, and the `CredentialVaultPorts` the wiring built (or `None`) |
| `first_login_admission` | `FirstLoginEnrolment` — a desktop's first-login enrolment, the `LoginAdmission` an embedded host is built with |
| `signing_key` | `DaemonSigningKey`, `load_signing_key` / `signing_key_path`, `auth_storage_looser_than_owner_only_on` |
| `vault_lifetimes` | `credential_vault_storage` — where the credential vaults live (`CredentialVaultStorage { dir, lifetimes }`) and how long they hold a pending sign-in (`github.pending_login_ttl_seconds`) and an unused open vault (`github.open_vault_idle_ttl_seconds`), with the `auth_storage` probe and the startup lifetime logs; the generic `spawn_credential_sweep` and `sweep_period` |
| `account_linking_provider` | `github_account_linking_provider` — the device-flow-only `GitHubOAuthProvider` an account link runs on, built from the login `client_id` (a public-client provider; the secret is never sent), or `None` for a stub or a `github:` block that serves no sign-in. It has no notion of a session, so nothing built on it can mint one. Used by `tddy-daemon`'s `account_linking` — [account-linking.md](../../tddy-accounts/docs/account-linking.md) |
| `github_pr_credentials` | `PrLookup` / `pr_lookup_for_caller`, the three outcomes a PR list reads by, and `retained_github_token`, the caller's GitHub token read from their open credential vault |
| `codex_oauth_relay` | authorize-URL validation and callback parsing — [codex-oauth-relay.md](./codex-oauth-relay.md) |
| `token_provider` | `MinterTokenProvider`, the token service's `TokenProvider` over the injected `RoomTokenMinter`, and `ROOM_TOKEN_TTL` — six hours, the same default `tddy_livekit::DEFAULT_LIVEKIT_JWT_TTL_SECS` names, spelled here because this crate names no LiveKit crate (as `tddy-session-sync` does) |

**A daemon's session tokens are a library part**, [`session-tokens/`](../session-tokens/README.md)
(`tddy-daemon-auth-session-tokens`): `SessionTokens`, `DirectorySessionTokenVerifier`, the
`KeyDirectory` port and `StandaloneKeyDirectory`, `SessionTokens::renew_agent` with
`AgentTokenRenewalRefusal` (below), and `AUTH_LOG_TARGET`. A caller that only signs or verifies
tokens depends on that part and not on this crate. This crate re-exports none of it.

The operator-side OAuth loopback tunnel and the `codex_oauth` participant-metadata parser it reads
live in the LiveKit plugin — [oauth-loopback-tunnel.md](../../tddy-daemon-livekit/docs/oauth-loopback-tunnel.md).
`tddy-daemon-auth` names no LiveKit crate in its `[dependencies]`; its mint suites keep
`tddy-daemon-livekit` and `tddy-livekit` as dev-dependencies.

## Services

| Service | Methods | Notes |
|---|---|---|
| `auth.AuthService` | 9 | GitHub sign-in by the redirect flow (`GetAuthUrl`, `ExchangeCode`) or the device flow (`StartDeviceLogin`, `PollDeviceLogin`), `GetAuthStatus`, `RefreshSession`, `Logout`, the credential vault's `UnlockVault` and `ResetVault`, and what a sign-in retains |
| `auth.LiveKitTokenService` | 1 | `MintLiveKitToken` — a room JWT |
| `token.TokenService` | 2 | session tokens |
| `loopback_tunnel.LoopbackTunnelService` | 1 | `StreamBytes`, the session-host end of the OAuth tunnel |

This crate links no `TokenService` implementation. `build_token_service_entry` builds the login gate and
hands it to the function its caller passes, which returns the mint behind it; the daemon passes
`tddy_service::TokenServiceImpl::authenticated`. That function owes the gate and the refusal of `daemon-*`
identities. The protocol comes from `tddy-service-interface`.

**No wire coordinate changed when this crate was cut out of `tddy-daemon`.** All four were already
their own protos, so no client migrated — which is why the identity boundary could be drawn early
without a breaking change riding along.

This crate depends on `tddy-github/api` only, never on the `tddy-github` implementation. The providers and `AuthServiceImpl` construction sit behind the `GitHubAuthPort` port in that api (`api/auth_port.rs`); `tddy-daemon` wiring injects `RealGitHubAuthPort`. The sign-in suites that need the real provider run in `whole/wiring-tests`, and the other suites inject a test double for the port.

## Which sign-in `github:` registers

`build_auth_entries_admitting` reads the `github:` block through one private decision,
`github_provider_kind`, and registers at most one `auth.AuthService`:

| `github:` holds | Provider | Flow it serves |
|---|---|---|
| `stub: true` | `StubGitHubProvider::new_with_callback`, with `stub_codes` registered through `register_code_mappings` | both; declared as `redirect` |
| `client_id` **and** `client_secret` | `RealGitHubProvider::new(client_id, client_secret, redirect_uri)` — a confidential client | redirect (the device flow works too, and never sends the secret) |
| `client_id` and **no** `client_secret` | `RealGitHubProvider::new_public(client_id)` — a public client | device |
| neither a stub nor a `client_id`, or no `github:` block | none — no entries; the resolver from the session identity is still handed back | none |

These are two configurations, not a fallback: a deployment declares which one it is by what it
supplies. A secret inside a downloadable application is public the day it ships, so a desktop
install is the public-client row. `redirect_uri` defaults to `http://{web_host}:{web_port}/auth/callback`
and feeds only the stub and the confidential client; a public client holds no callback. A block
naming neither a stub nor a `client_id` registers no auth service, and the integration board reports
GitHub sign-in `Misconfigured` naming `github.client_id` — the vaults stay unopened, because no
login can ever complete to fill one.

**A public client refuses the redirect flow.** Its `GetAuthUrl` and `ExchangeCode` both answer
`failed_precondition`, naming the device flow, so an operator is never sent to GitHub and back for an
exchange that cannot complete.

**The flow is declared, never inferred.** `GitHubAuthFlow { Redirect, Device }` (`as_str()`:
`"redirect"` / `"device"`) is what `github_auth_flow(config)` returns, from the same
`github_provider_kind` the builder reads, so the flow a dashboard is told can never differ from the
provider serving it. `None` is a daemon that registers no `auth.AuthService`. `tddy-daemon` carries
it as `auth_flow` on both client-config paths — `GET /api/config` (`server.rs`, from `main.rs`) and
`GetClientConfigResponse.auth_flow` (`daemon_config_service.rs`) — and omits the field for `None`.

**Device-flow handlers.** `StartDeviceLogin` returns GitHub's device code, user code, verification
URI, expiry and interval, and remembers nothing. `PollDeviceLogin` answers `PENDING`, `SLOW_DOWN`
(with the interval to adopt), `DENIED`, `EXPIRED`, or `COMPLETE` with the same `session_token`,
`user` and `refresh_token` `ExchangeCode` returns. Both flows finish through
`AuthServiceImpl::complete_login`, so a device login is admitted, retained and minted exactly as a
redirect login is — see [`tddy-github` device-flow.md](../../tddy-github/docs/device-flow.md).

## Credential vaults

A real login's GitHub access token is sealed into **that operator's credential vault**,
`auth_storage/credentials-<hex login>.vault` — encrypted under a key the operator's vault
passphrase derives, never in plaintext. The format, the key derivation, the vault states and the
unlock slots are `tddy-credentials`'
([credential-store.md](../../tddy-credentials/docs/credential-store.md)); the RPCs that act on them
are `tddy-github`'s `AuthServiceImpl`. This crate builds the registry and reads from it.

**Construction.** This crate builds no vaults. `credential_vault_storage(fs, config)` resolves the
storage: `None` with no `github:` block, no `auth_storage` or no provider; otherwise it probes the
directory (create it `0700`, write and remove `credentials.probe`), warns once about a directory
looser than `0700`, logs the lifetimes, and returns `CredentialVaultStorage { dir, lifetimes }`.
`tddy-daemon`'s wiring (`runtime/identity.rs`) builds one `SessionVaults` from that, plus the daemon's
one `UnlockThrottle`, and passes both as `CredentialVaultPorts` to `build_auth_entries_admitting` and
to the session host for PR-status reads. `build_auth_entries` / `build_auth_entries_with` keep their
signatures, probe through `credential_vault_storage`, and build no vaults. No `auth_storage` → `None`: logins succeed, report the vault `NONE`, and PR status
is *unavailable*. A stub provider's logins get a vault too — they report its state and may create,
unlock and reset it — but their synthetic GitHub token is never retained, and PR lookups in stub mode
stay *empty* (`github.stub` decides them, not the vault).

**`github.pending_login_ttl_seconds`.** A sign-in over a closed vault (`LOCKED`, `UNINITIALIZED`)
holds its token in memory, unsealed, until the passphrase opens the vault, and that waiting token is
also what permits choosing a first passphrase or a reset. Both expire:

| `github:` key | Value | Meaning |
|---|---|---|
| `pending_login_ttl_seconds` | absent | 600 — ten minutes |
| | `0` | never: held until an unlock, a logout or a restart; a startup `warn` says so |
| | `1` … `604800` | that many seconds (at most the seven-day refresh window) |

**Where the meaning is decided.** The daemon's config (`tddy-daemon-kernel`) reads both lifetimes
as a plain `Option<u64>` — a negative or non-numeric value fails the config load, naming the
setting — and nothing more. `vault_lifetimes::VaultLifetimes::of(github)`, applied by `credential_vault_storage` once it has a `github:` block, applies the defaults, `0` =
never, and the ceiling, `tddy_github::REFRESH_TOKEN_TTL`: a value past it is an `Err` naming the
setting and its limit (`github.pending_login_ttl_seconds is at most 604800 …`), so **the daemon does
not start** — with or without `auth_storage`. It lives here because this crate already names the
session-token values through `tddy-github/api`, and the kernel must not. `tests/vault_lifetime_config_acceptance.rs` pins it from
yaml through `build_auth_entries` and `credential_vault_storage`. At startup
`credential_vault_storage` logs the lifetime at `info` (target `tddy_daemon::auth`).
`SessionVaults` checks the lifetime on every access.

**`github.open_vault_idle_ttl_seconds`.** An unlocked vault keeps its data key in memory for the
PR-status reads, and session tokens are stateless, so a lineage that stops coming back without
logging out would keep it open until the daemon exits. So a vault nothing **uses** — a sign-in
sealing into it, an unlock, a refresh reopening or rotating through it, or a credential read
through `retained_github_token` — is closed, and its data key dropped, after:

| `github:` key | Value | Meaning |
|---|---|---|
| `open_vault_idle_ttl_seconds` | absent | 604800 — seven days, `tddy_github::REFRESH_TOKEN_TTL` |
| | `0` | never: held until its last lineage logs out or a restart; a startup `warn` says so |
| | `1` … `604800` | that many seconds (at most the refresh-token lifetime) |

Resolved by `VaultLifetimes::of` like the pending lifetime; `credential_vault_storage` logs it at
`info` at startup. A closed vault is exactly
a restarted daemon's: `LOCKED`, PR status *unavailable* with the reopen reason below, and the next
refresh presenting an unlock key reopens it. Each closing is logged at `info` by `tddy-credentials`
(target `tddy_credentials::sessions`) with the login and how long the vault sat unused.

**The sweep.** `spawn_credential_sweep` — spawned by `runtime::build` where the vaults are injected —
looks every min(pending lifetime, idle lifetime, 60 s): `expire_pending` for a pending token nobody
touches, `evict_idle` for an open vault nobody looks up, each skipped when its lifetime is `0`. It
holds the vaults weakly, ends when the daemon drops them, and is not started at all when both
lifetimes are `0`. (Renamed from `pending_logins::spawn_pending_login_sweep` when it took on the
second kind.)

**The PR-status read.** `retained_github_token(vaults, login)` reads the caller's token by the
vault's state, and names the remedy when it cannot:

| State | Answer |
|---|---|
| no vaults (no `auth_storage`), or `UNINITIALIZED` with no token waiting | `Ok(None)` — `pr_lookup_for_caller` then says to sign in to GitHub again |
| `LOCKED` | `Err` — "your credential vault is locked on this daemon — unlock your credential vault with its passphrase, or it reopens at your next session refresh" |
| `UNINITIALIZED` with a token waiting | `Err` — "your GitHub credential is waiting for a credential vault — unlock your credential vault by choosing its passphrase" |
| `OPEN` | the sealed `github` record for the login, or `Ok(None)`; an unreadable vault is logged with its detail (`tddy_daemon::github_pr_credentials`) and answered with a reason that carries none of it. The read goes through `SessionVaults::use_open`, so it counts as a use and keeps the vault open another idle lifetime |

`pr_lookup_for_caller(stub_mode, stored)`'s three outcomes — `Empty`, `Unavailable(reason)`,
`Perform(token)` — are what the PR list reads by, unchanged by where the token comes from.

### Development vaults without a passphrase

`github.dev_vault_without_passphrase: true` makes the auth service create and open every closed vault
under the **empty passphrase** itself, so a dev run (`./web-dev`, `./desktop-dev`; both dev configs
set it) never prompts:

- **at sign-in** (`retain_the_login_credential`) and **at every refresh** (`reopen_the_vault`, after
  the presented unlock key, if any, failed to open it), `AuthServiceImpl::open_without_passphrase`
  unlocks a `LOCKED` vault with `""`, or creates an `UNINITIALIZED` one, and the response reports
  `OPEN` with the lineage's unlock key. `CredentialVaultPrompt` therefore never shows;
- creating needs a waiting sign-in (`SessionVaults::create` → `NoFreshLogin` otherwise), so at a
  refresh the service first notes a credential-less sign-in — exactly what a stub sign-in notes — and
  a session that signed in before the vault existed, or before a restart, gets one without signing in
  again. `tddy-credentials` is unchanged;
- a vault created under a **real passphrase** is never opened, reset or replaced: `""` does not open
  it, it stays `LOCKED`, and the prompt asks for that passphrase as without the setting.

It is fenced as a development exclusion, because anyone can derive the key such a vault is sealed
under — what is linked into it (provider accounts) is as good as plaintext under `auth_storage`:

- `dev_vault::vaults_without_passphrase(github)`, called beside `VaultLifetimes::of` in
  `build_auth_entries_admitting`, **refuses to start** a daemon with the setting unless `stub: true`,
  naming the setting, and logs a startup `warn` when it is on;
- `provider_auth_entry` passes it to the stub provider's service only; `AuthServiceImpl` also ignores
  it for any provider whose access tokens are real (`issues_usable_access_token`).

`whole/wiring-tests/tests/dev_vault_without_passphrase_acceptance.rs` pins: a stub sign-in finds its vault open; a
refresh after a restart reopens it with no unlock key; a session signed in before the vault existed
gets it at refresh; a real-passphrase vault stays `LOCKED` byte for byte; a real-GitHub daemon does
not start; both checkout dev configs keep vaults and pass the check.

## First-login enrolment

The GitHub → OS-user mapping is `users.yaml`. A server's is written by whoever installs it — under
`tddy-supervisor`, by its operator, and never by the daemon. A login GitHub vouches for is minted a
session whether or not it is mapped, and each token-gated RPC refuses an unmapped caller
`permission_denied: user not mapped to OS user`. A desktop install has nobody to write `users.yaml`,
so its **first** login from its own window is written down as it completes.

`FirstLoginEnrolment::new(users, config_path, os_user, fs)` (`fs` is the `Arc<dyn Fs>` port the write
goes through) implements `tddy_github::LoginAdmission`,
which `AuthServiceImpl` asks before it retains or mints anything:

```rust
fn admit(&self, github_login: &str, transport: RequestTransport) -> Result<(), Status>;
```

`transport` is how the completing call — `ExchangeCode` or a completing `PollDeviceLogin` — reached
the daemon, as the host that received it stamped it
([`tddy-rpc` request-transport.md](../../tddy-rpc/docs/request-transport.md)). `admit` decides, in
order:

| Situation | Outcome |
|---|---|
| `github_login` is already mapped | admitted |
| unmapped, and `transport` is anything but `InProcess` | admitted **unmapped**, nothing written; logged. Its RPCs are refused `permission_denied` |
| unmapped, `InProcess`, and the mapping is empty | **enrolled**: the row `github_login → os_user` is persisted to the `users.yaml` beside `config_path` (`daemon.yaml` is left unchanged), then applied to the shared `LiveUsers`, then the session is minted |
| unmapped, `InProcess`, and `users.yaml` already names somebody (`EnrolmentRefusal::AlreadyEnrolled`) | admitted **unmapped**, nothing written; logged. A second account is not added by signing in |
| `users.yaml` cannot be read or rewritten, including one that has gone (`EnrolmentRefusal::ConfigNotWritable`) | refused `failed_precondition`, naming the reason. Nobody is mapped, so the login does not appear to work and then vanish on restart |
| the mapping is `tddy-supervisor`'s (`EnrolmentRefusal::OwnedBySupervisor`) | refused `failed_precondition`, saying to map the user in `users.yaml` and restart the daemon; logged. A supervised daemon is never built with an admission, so this is a guard, not a path |

**Only `InProcess` enrols.** `is_this_desktops_window` is an **exhaustive** match with no wildcard
arm: `InProcess => true`, and `LiveKit`, `UnixSocket`, `Pipe`, `Http`, `Grpc` and `Direct` all
`=> false`. A transport added later must be decided there rather than inherit enrolment. The same
`auth.AuthService` is served on the LiveKit common room and the agent tool socket too, and a login
completed over either is somebody who is not necessarily at this machine — a room peer, a co-located
process. On an unenrolled desktop such a login writes nothing, and the desktop can still enrol its
own window's login afterwards.

**Which deployments enrol** is decided where the daemon is assembled, not here: `tddy-daemon`'s
`runtime::build` builds a `FirstLoginEnrolment` only for an embedded host started from a config file,
mapped to the OS user the process runs as — see
[daemon-endpoint.md](../../tddy-daemon/docs/daemon-endpoint.md#first-login-admission). A server
never has an admission, and `build_auth_entries_with` is `build_auth_entries_admitting(.., None)`.

The persistence — the `users.yaml` write, the in-memory row every service sees, and the lock that
serialises it against `UpdateConfig`'s rewrite of `daemon.yaml` — is `tddy-daemon-kernel`'s
([daemon-kernel.md](../../tddy-daemon-kernel/docs/daemon-kernel.md#users-the-live-holder-and-first-login-enrolment)).
`os_user_for_github` is unchanged by all of it: an unmapped login is still `None`, with no default
arm.

**Known limits.** Enrolment is decided by the transport of the *completing* poll only; the
`StartDeviceLogin` that issued the code is not bound to it. That is not exploitable — a device code is
returned only to its starter — but binding an attempt to its starting transport would be defence in
depth. `admit` does its one file write synchronously under a `std::sync::Mutex` on an async RPC task;
it happens once per deployment, and `spawn_blocking` would be the tidier shape.

## One key signs one thing

Each daemon signs session tokens with an **Ed25519 key of its own**, and
`config.livekit.api_secret` signs LiveKit room JWTs and nothing else. The token format is
`tddy-github`'s ([session-token.md](../../tddy-github/docs/session-token.md)); the key material, its
at-rest posture and the way a peer's key is found are this crate's.

**`DaemonSigningKey`** is the keypair. `load_signing_key(config)` finds it at
`signing_key_path(config)` — `auth_storage/signing_key.pem` when `auth_storage` is set, else
`<tddy_data_dir>/auth/signing_key.pem` — and **refuses** a config naming neither, rather than
repeating the runtime's data-directory rule (`runtime::build` pins its resolved `tddy_data_dir`
before asking). `DaemonSigningKey::load_or_generate_on`:

- **loads** an existing key and never regenerates over it — a present but unusable file is a
  damaged or exposed identity, and replacing it would destroy the only copy every peer learned;
- **refuses** a key file any other account can read or write, and does not repair it — a key that
  has been readable may already have been read;
- **generates** on first boot through `write_atomic_with_mode` at `0600` into a private staging
  file, then **hard-links** it into place. A link, unlike a rename, refuses to replace an existing
  file, so two daemons booting on one data directory cannot each keep a different key: the loser
  discards its own and loads the winner's.

There is no in-memory fallback: a daemon that cannot persist its identity would mint a new one on
every restart and end every live session.

The key id is derived from the public key (`KeyId::of`), so `DaemonSigningKey::signer()` needs no
second argument and cannot be handed a mismatched id.

**`DaemonSigningKey::sign(message: &[u8]) -> Vec<u8>`** signs arbitrary bytes with the same identity
key, for an attestation that is not a session token and defines its own signed envelope —
`#keyring` 6/9's peer advertisements, today. `signer()`'s `SessionTokenSigner` stays the one path for
session tokens themselves; `sign` is the escape hatch for everything else this daemon's identity
needs to attest to.

**`DaemonSigningKey::verifying_key()`** returns the public half directly, for a caller that already
has the keypair in hand and does not need to go through `KeyDirectory` to check its own signature.

**`KeyDirectory`** is the port through which a daemon resolves a *peer's* key:
`async fn public_key_for(&KeyId) -> Result<Option<VerifyingKey>>`. It resolves and does nothing
else — how a daemon's own key reaches its peers is the transport's business, and on a LiveKit fleet
the key rides the common-room advertisement the discovery loop publishes, in a crate this one may
not depend on. `StandaloneKeyDirectory` answers `None` to every id: Tddy Desktop's shape, and every
daemon's without a common room. The fleet implementation, `CommonRoomKeyDirectory`, is
`tddy-daemon`'s ([daemon-endpoint.md](../../tddy-daemon/docs/daemon-endpoint.md)).

**`DirectorySessionTokenVerifier`** reads a token's `kid`, compares it with the local key (held
directly, so a daemon always verifies its own tokens), otherwise resolves it through the directory,
then checks the signature. An unknown id is `UnknownKeyId` — never retried against another key.
It implements `tddy_github::SessionTokenAuthority`, so `AuthServiceImpl`'s status and refresh paths
accept exactly the peers the RPC gate accepts.

**`verify_now` polls once.** Every token-gated RPC authenticates through the synchronous
`SessionUserResolver`, so `verify_now` polls the async verification **exactly once** with a no-op
waker; a lookup still pending is refused as `UnknownKeyId` and dropped, never waited for. That is
safe with the directories that exist — the local key needs no lookup, `StandaloneKeyDirectory`
answers immediately, and `CommonRoomKeyDirectory` reads an in-memory snapshot behind a `std` lock.
A future I/O-backed directory must keep a local view that a background task refreshes and answer
from it; one that awaited inside `public_key_for` would refuse every peer token as unknown, with a
warning naming the key id rather than a loud failure.

**`SessionTokens`** is one signer plus one verifier (`SessionTokens::new(signer, directory)`: the
verifier takes the signer's own public key, so the two cannot hold different keys), built **once per daemon** in `runtime::build` —
by [`session_identity.rs`](../../../tddy-daemon-auth/src/session_identity.rs)'s
`build_session_identity`, which loads the key with or without a `github:` block — and handed to
`build_auth_entries_admitting`, the local socket, `local_token.LocalTokenService` and the session
host's split and jailed-codebase agent credentials. No path may construct a second key — that would
be an identity no peer was told about. `build_auth_entries(config, …)` is the standalone shape of the
same build for a daemon that belongs to no fleet: it loads the key unconditionally too and returns
the working resolver on every path; only `auth.AuthService` needs a `github:` block, and with none
the result carries no entries.

**`SessionTokens::renew_agent(current, session_id)`** re-mints a session agent's own token: the
agent's `tddy-tools --mcp` calls it through the reserved `tddy.token.RenewAgentSession` exec-tool
name (`tddy-daemon-rpc`'s `exec_tool/agent_token_renewal.rs`) before the 24 h token runs out, so an
agent that outlives one minting keeps its tools. Renewal is deliberately narrow — it accepts only a
still-valid agent access token signed by **this** daemon (`claims.kid` must be the local key id) for
the session the renewal names, and answers a token with the same identity, principal and session,
valid for another `AGENT_TOKEN_TTL`. An expired token is never revived — renewal extends a
credential, it never replaces one; a token that expired anyway is re-minted when the daemon resumes
the session. The refusals (`AgentTokenRenewalRefusal`): `NotVerified` (expired, forged, malformed or
signed by an unknown key), `NotSignedHere` (another daemon's key), `NotAnAgentToken` (a user's, a
relay's or a refresh token — a user's token cannot buy an agent token), `WrongSession` (the token
was minted for another session).

**The LiveKit crate never reaches this one.** Room JWTs cross the boundary through the
`SessionTokenMinter` port, and peers' keys cross it as opaque strings `tddy-daemon` decodes;
`tests/dependency_boundary_unit.rs` on the LiveKit side pins `tddy-daemon-auth` off its dependency
path, so neither port can quietly stop being one.

## This crate is smaller than "auth" suggests

The host-key path — `host_keypair`, `host_private_key`, `ssh_agent`, `ssh_agent_add`, 1,994
production lines — lives in [`tddy-host-service`](../../tddy-host-service/docs/host-service.md),
because `AddHostKey` and `ListHostKeyCandidates` are host-service methods and because that move is
what cut the `host_tooling ⇄ ssh_agent` cycle.

The boundary is real rather than convenient: **what is here signs and verifies; what is there
unlocks and loads.**

`daemon_settings` and `daemon_config_service` are not here either. They serve the daemon's own
configuration, which is wiring.

## Secrets at rest

The signing key and the `auth_storage` probe are written through
`tddy_core::atomic_file::write_atomic_with_mode`; the credential vaults through `tddy-credentials`'
own owner-only swap-then-rename writer (`atomic.rs`, the same shape, inlined so that crate does not
depend on `tddy-core`). Both stage to a swap file and rename. A crash mid-write leaves the previous value intact; an empty secrets file reads as
"no credential", which surfaces to an operator as a re-auth prompt rather than as the write failure
it is — so the truncate-in-place path this crate would otherwise have carried is not one it can
tolerate at its centre.

**The mode-aware variant, not the plain one.** `write_atomic` carries permission bits over from an
*existing* target, so a **first** write through it would create the swap file at the process umask
and publish a world-readable credential store.

**`ensure_owner_only_dir` builds the directory with `DirBuilder::recursive(true).mode(0o700)`**, and
that has two consequences worth stating rather than discovering:

1. An **existing** storage directory does not have `0o700` re-imposed on every write, so the
   daemon never overrules an operator's deliberate `chmod`. An `auth_storage` more permissive than
   `0700` is instead **warned about once, at startup**, by `build_auth_entries_admitting`
   (`auth_storage_looser_than_owner_only_on`), and left as it is. A directory's mode governs listing
   and traversal, not the contents of the `0600` files inside it, so the signing key and the credential
   vaults are protected by their own modes even in a loose directory.
2. The mode applies to **every** directory the call creates, not just the leaf. With
   `auth_storage = /var/lib/tddy/auth` and no `/var/lib/tddy`, that parent is created `0700` and
   owned by the daemon user rather than taking the process umask. The signing key's directory is
   created the same way.

An unwritable `auth_storage` fails `build_auth_entries` outright. Retention is a hard login
dependency — a failed `put` fails the exchange — so an unwritable path breaks *every* login rather
than merely degrading PR status, and `install` only creates and chowns `/var/lib/tddy` on the
root/systemd path, which makes this a reachable misconfiguration rather than a theoretical one.

## Log targets still name `tddy_daemon`

`tddy_daemon::auth` (`AUTH_LOG_TARGET`, declared by the session-tokens part, which `tddy-daemon`'s runtime logs its signing identity
under too), `tddy_daemon::codex_oauth`, `tddy_daemon::github_pr_credentials` and
`tddy_daemon::oauth_tunnel` are the targets this crate logs under, and they are kept deliberately: a
log target is an operator's `RUST_LOG` filter, and renaming it to match the crate would silently
break every filter already selecting it. A fleet-wide rename is its own change with its own release
note. `tddy-host-service` set the same precedent in node 1.

## Tests

```bash
./test -p tddy-daemon-auth
./test -p tddy-daemon-auth-whole-wiring-tests
scripts/bazel-run.sh test //packages/tddy-daemon-auth/session-tokens:all
```

The suites that mint real room tokens need `tddy-daemon-livekit`'s minter, and the suites that need a
real vault, real accounts or the real throttle need those deep crates, so they all live in the tests-only
part `whole/wiring-tests`.

| Suite | Covers |
|---|---|
| `tests/auth_service_acceptance.rs` | `GetAuthUrl`, `ExchangeCode`, `GetAuthStatus`, `RefreshSession` and `Logout` answering from this crate, plus a refusal of a token signed by a key this daemon does not know |
| `tests/device_login_acceptance.rs` | a daemon holding only a public `client_id` registering `auth.AuthService`, refusing `GetAuthUrl` `failed_precondition` and declaring the `device` flow; a stub daemon declaring `redirect`; a started device login handing out the stub's code, verification URI, expiry and interval; an approved login yielding the session `ExchangeCode` would have, whose token then authenticates `GetAuthStatus` |
| `first_login_admission.rs` (inline) | every non-`InProcess` transport admitting an unmapped first login and leaving `users.yaml` byte-identical; `InProcess` enrolling into `users.yaml`, in memory and on reload; a deployment whose files have gone refused `failed_precondition` with nobody mapped |
| `whole/wiring-tests/tests/token_mint_acceptance.rs` | the two mints this crate serves, over the daemon's real room-token minter: what a minted JWT grants, the refusals, and the common-room switch |
| `whole/wiring-tests/tests/token_service_acceptance.rs` | `MintLiveKitToken` and `token.TokenService` minting room JWTs against `config.livekit.api_secret` (its only job), each verified with `livekit_api::access_token::TokenVerifier` — and a server holding a *different* secret refusing the same JWT, without which the positive cases assert nothing |
| `whole/wiring-tests/tests/cross_crate_session_token_acceptance.rs` | a token signed here authenticating a call to a service in another crate. The far side is `tddy-service` deliberately: this crate cannot reach the daemon's own services, which is exactly the property below |
| `tests/per_daemon_signing_identity_acceptance.rs` | daemon A's token verifying on daemon B once B's directory holds A's key — B's directory is asked for exactly A's key id — and an unseen key id refused with no fallback |
| `session-tokens/src/agent_token_renewal.rs` (inline) | an agent token near expiry renewed past its old expiry with the same identity, principal and session; an expired token refused, never revived; a user's token refused; a renewal for another session refused; another daemon's token refused with the unknown-key-id error; a known peer's agent token refused `NotSignedHere` |
| `session-tokens/src/verifier.rs`, `tokens.rs` (inline) | a directory lookup that cannot answer on the first poll refused without waiting; a failed lookup answering `UnknownKeyId`; `login_resolver` accepting access tokens only and no token of an unknown key |
| `tests/auth_without_livekit_acceptance.rs` | a daemon with no `livekit:` block completing a sign-in through the served `ExchangeCode`, and the token it returns resolving to that login |
| `tests/auth_storage_posture_warning_acceptance.rs` | exactly one startup warning for a `0755` `auth_storage`, none for `0700` |
| `signing_key.rs` (inline) | generate once at `0600` and reuse byte-identically across a restart; a group-readable key refused and left unrepaired; the key's location from `auth_storage` or `tddy_data_dir`, and a refusal with neither. The first-boot hard-link race has no dedicated test |
| `tests/dependency_boundary_unit.rs` | `tddy-daemon` is absent from this crate's dependency closure, read from `WorkspaceGraph` (the graph Cargo resolves, however a manifest spells a dependency) — with a third test asserting the walk actually reaches `tddy-daemon-kernel`, so a walk that silently found nothing cannot pass as a clean result |
| `whole/wiring-tests/tests/login_opens_the_credential_store_acceptance.rs` | a login reporting `OPEN`, `LOCKED` or `UNINITIALIZED` and retaining its token accordingly; after a restart, a fresh login with a **new** token (the fake GitHub in `whole/wiring-tests/tests/support/mod.rs` mints one per exchange) `LOCKED`, then opening the same vault with the passphrase; a wrong passphrase `failed_precondition` with the file unchanged; a reset setting the old vault aside; a stub login reporting `UNINITIALIZED` with nothing on disk, then creating its vault with a first passphrase; no passphrase in any log line, file or response |
| `whole/wiring-tests/tests/vault_unlock_across_restart_acceptance.rs` | a restart plus a refresh presenting the unlock key reopening the vault with no passphrase, and PR status performing; the key rotating; another user's key refused; a key that no longer opens still refreshing with `""`; a refresh that cannot read the vault handing the presented key back; no GitHub token in a refresh or device-login response; two tabs refreshing with one key at once |
| `whole/wiring-tests/tests/credential_vault_guard_acceptance.rs` | a create or reset refused without a fresh sign-in's waiting token; a refresh token refused where an access token belongs; a passphrase outside the accepted lengths refused; a reset refused while open; a key-less logout dropping the waiting token; wrong passphrases throttled, with the retry-after named (the set-aside cap is `tddy-credentials`' `sessions.rs` tests) |
| `whole/wiring-tests/tests/pending_login_expiry_acceptance.rs` | past `pending_login_ttl_seconds`, a first passphrase or a reset refused with *sign in to GitHub again* and the state unchanged; the sweep dropping an untouched token; no sweep at `0`; the startup, hold, expiry and refusal logs, none carrying a token or passphrase |
| `whole/wiring-tests/tests/open_vault_idle_expiry_acceptance.rs` | past `open_vault_idle_ttl_seconds` unused, PR status unavailable exactly as after a restart, and a refresh with the unlock key reopening the vault; a PR-status read and a refresh each keeping it open; `0` never closing it; the sweep closing a vault nobody looked at, and its period across both lifetimes; the startup `info` / `warn` and the closing log (login and idle seconds, no secret). Log capture is `whole/wiring-tests/tests/support/captured_log.rs` |
| `tests/vault_lifetime_config_acceptance.rs` | from a yaml config through `build_auth_entries` and `credential_vault_storage`: both lifetimes' defaults (600 s, `REFRESH_TOKEN_TTL`), `0` as never, explicit values taken; a value past a week refusing to start naming the setting and `604800`, with and without `auth_storage`; a negative value refused by the config load, naming the setting |
| `tests/pr_lookup_credentials_acceptance.rs` | `pr_lookup_for_caller`'s `Empty`, `Unavailable(reason)` and `Perform(token)` |

## Related

- [codex-oauth-relay.md](./codex-oauth-relay.md) — authorize-URL validation and callback parsing
- [oauth-loopback-tunnel.md](../../tddy-daemon-livekit/docs/oauth-loopback-tunnel.md) — the operator TCP + `StreamBytes` bridge, in the LiveKit plugin
- [`tddy-daemon-livekit`](../../tddy-daemon-livekit/docs/livekit-service.md) — mints room JWTs through a port, and carries each daemon's advertised key as opaque strings
- [`tddy-github` session tokens](../../tddy-github/docs/session-token.md) — the `v2` format these keys sign
- [`tddy-github` device flow](../../tddy-github/docs/device-flow.md) — the provider seam, both sign-in flows and `LoginAdmission`
- [`tddy-rpc` request transport](../../tddy-rpc/docs/request-transport.md) — the stamp `FirstLoginEnrolment` reads
- [`daemon-endpoint.md`](../../tddy-daemon/docs/daemon-endpoint.md) — `CommonRoomKeyDirectory`, the fleet's `KeyDirectory`
- [`tddy-daemon-kernel`](../../tddy-daemon-kernel/docs/daemon-kernel.md) — where `SessionUserResolver` is defined
- [`connection-service.md`](../../tddy-daemon/docs/connection-service.md) — what authenticates with the resolver
- [Codex OAuth relay (product)](../../../docs/ft/daemon/codex-oauth-relay.md)
- [changesets/](./changesets/)

## No retained GitHub token

A login's GitHub access token is not retained beside the credential vault: nothing declares a login-keyed
GitHub token store, the session path does not reach for the operator's login-time token, and no crate
resolves a GitHub token from the process environment. Which token a GitHub operation uses is decided by
the account the project is assigned ([resolution](../../tddy-accounts/docs/github-identity-resolution.md)).
Pinned by `tests/login_time_token_store_is_retired.rs`.
