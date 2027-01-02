# Daemon endpoint (tddy-daemon)

After the `#unbundle` stack, **`tddy-daemon` is wiring only**: it loads configuration, assembles every
RPC service from its owning crate, serves them on HTTP `/rpc`, LiveKit, and the local Unix socket, and
implements **`daemon_config.DaemonConfigService`** for its own settings. It does not implement session
lifecycle, projects, tools, hosts, or any other subsystem RPC.

## What stays in this crate

Twelve source modules under `src/`: `main`, `lib`, `server`, `startup`, `runtime`, `config`,
`daemon_settings`, `daemon_config_service`, `local_socket_server`, `common_room_key_directory`, `index_daemon` (with `index_daemon_body`). `src/lib.rs` declares those and nothing else — it carries no re-export facade,
and `config` is the single forwarding module, to `tddy-daemon-kernel`, which owns the configuration
this crate loads.

`runtime.rs` derives each `ServiceEntry` from configuration and returns handles; nothing that listens,
dials, or runs forever is started there.

`runtime` is a module directory. `runtime::build` is five calls over a `BuildContext`
(`runtime/build_context.rs`, the state its stages share): resolve the `Identity`
(`runtime/identity.rs` — data directory, host registry, signing identity, room-token minter, auth
entries), open the context's registries and integrations (`runtime/integrations.rs` — common room,
shared session managers, LiveKit's ports, Telegram, relay mode), mount the session-bound services
(`runtime/mount.rs`, with `mount_host.rs` for the session host and its code-intelligence executors —
calling `runtime/last_run_sweep.rs::sweep_what_the_last_run_left` before the host serves or resumes
agents to remove dead-owner session pointers under `<tddy_data_dir>` via
`tddy_agent_launch::session_pointer_sweep::sweep_stale_session_pointers_on`, logging the removed count
at `info` and any warnings at `warn`, alongside sweeping stale headless conversation files and
dropping legacy project stack records (each of those two sweeps logs and skips a conversation or
project it cannot clean instead of aborting for the rest) —
`mount_entries.rs` for the RPC families above it, `mount_app_debug.rs` for the app debug tools,
`mount_accounts.rs` for screen sharing, accounts and
credential sync, and `mount_socket.rs` for the binary host's tonic local socket; the workspace-root
and runner helpers live beside them in `runtime/mount/workspace_roots.rs`), mount the daemon's own
settings service, and serve the common room. The rest of the directory is what `build` hands back or
reads: `runtime/tasks.rs` (`RuntimeTasks` and the children they start, unstarted until the host calls
`spawn`, which also starts `tddy_worktree_service::bazel_cache::collect_periodically`, the hourly
collection of this host's Bazel caches), `runtime/env.rs` (`apply_env_overrides` and the data-directory rule) and
`runtime/telegram_wiring.rs` (`build_telegram`, `split_room_hosting`). Every path a caller outside the
module names — `tddy_daemon::runtime::{build, split_room_hosting, spawn_common_room_discovery_task,
DaemonRuntime, RuntimeOptions, RuntimeHost, RuntimeTasks, …}` — resolves through `runtime.rs`.

It also chooses the executor that answers a session's `Lsp*` tools. With an `index_daemon:` section, it
registers `tddy_lsp_executor::index_backed`'s index-backed executor, whose channel is the
`IndexDaemonRegistry` (`index_daemon/lsp_channel.rs`: `connect`, the same call the code pane's
navigation forwards through); without one, it registers the registry-backed `TddyLspExecutor`.
Registration is first-wins per process, so the choice is made before the registration. The same
executor is registered twice, with the relay (which decides what a session is offered) and with the
tool engine (which answers the call). The
`TddyLspExecutor` is built either way, because its registry is what the idle-reaper loop drives; with an
index selected that registry stays empty.

With an `index_daemon:` section it also registers `tddy_lsp_executor::restructure_via_index::IndexRestructureExecutor`,
from the same `IndexChannel`, with `register_restructure_executor` in the relay and in the tool engine;
without the section nothing is
registered and a session's `restructure_*` tools are not advertised. The jail gate is derived from that
registration (`restructure_tools_env` in `tddy-session-lifecycle`), so the two cannot disagree.

`IndexDaemonSpawn::from_config` turns the section into the spawn plan: the program
(`binary_path`, else resolved beside the daemon's executable or on `PATH`), the socket, the two budgets,
`rust_analyzer_path` — handed to the child as `--rust-analyzer <path>` after `--grpc-uds <socket>` — and
`env`, set on the child on top of the daemon's own environment, which is how rust-analyzer and the
`cargo`/`rustc` it runs get a toolchain on a host that has none on its `PATH`.

When `index_daemon:` is configured, `runtime::build` constructs the `IndexDaemonRegistry` **before** the
session host, because the registry is the `IndexChannelSource` of the `CodeNavigationServiceImpl`, which serves the Code pane's
`CodeSession` and the header's `WatchCodeIndex`; no progress is held in the daemon — it is per worktree
root in the index daemon. The registry's `idle_timeout_secs` also sets how often an open `CodeSession`
reports itself in use (`keep_alive_every`: a third of it, clamped to 100 ms–60 s). A session start loads no
code index. See
[code-navigation-service.md](code-navigation-service.md#warming-a-sessions-index).

### Assembling the session host and the RPC families

`runtime::build` builds the `DaemonSessionHost` with every `with_*` first, then calls
`tddy_daemon_rpc::RpcHandlers::install(host)`, which builds the Project, Catalog, ExecTool and
PR-stack handlers from the host's state and installs them on it as its `DaemonRpcFamilies` port.
**That install is the last step before the host goes behind its `Arc`**: the handlers share the
host's `Arc`s, so a `with_*` applied afterwards would leave them holding the value it replaced (the
lifecycle crate `debug_assert`s this). The four families' local-socket services
(`rpc_handlers.project_service()`, `catalog_service()`, `exec_tool_service()`,
`work_queue_service()`) and their transport entries (`rpc_handlers.entries()`) come from the returned
handlers, and `BinaryLocalSocketServices` names `ProjectServiceImpl<ProjectRpcHandler>`,
`CatalogServiceImpl<CatalogRpcHandler>`, `ExecToolServiceImpl<ExecToolRpcHandler>` and
`WorkQueueServiceImpl<WorkQueueRpcHandler>`. See
[tddy-daemon-rpc](../../tddy-daemon-rpc/docs/architecture.md).

**The credential vaults** are one of those `with_*`. `AuthBuildResult::credential_vaults` — the
one `SessionVaults` registry `build_auth_entries_admitting` built over `auth_storage`, shared with
`auth.AuthService` — is handed to the host (`with_credential_vaults`), where the PR-stack handler
reads a caller's GitHub token from it. At the same point `build` starts the credential sweep,
`tddy_daemon_auth::vault_lifetimes::spawn_credential_sweep(&vaults)`, which drops a sign-in's
waiting GitHub token once `github.pending_login_ttl_seconds` has passed and closes an open vault
nothing has used for `github.open_vault_idle_ttl_seconds` (no task when both are `0`). The same
registry backs `accounts.AccountsService`: `build` registers
`tddy_accounts::build_accounts_entry` over a `SessionVaultAccountStore` built from those vaults and a
clone of the session-token → GitHub-login resolver the other per-user services take (the login is the
vault's subject)
([accounts-service.md](../../tddy-accounts/docs/accounts-service.md)). The service is assembled by
`account_linking::accounts_service_over`, which also wires account linking
(`GitHubAccountLinker` and `VaultLinkedAccountStore`, over
`tddy_daemon_auth::github_account_linking_provider`) — and wires none for a stub GitHub provider, so
the two link RPCs answer `FAILED_PRECONDITION` there
([account-linking.md](../../tddy-accounts/docs/account-linking.md#daemon-wiring-tddy-daemon)). It
always wires provider accounts over the same store, with `provider_model_probe::HttpProviderModelProbe`
(`reqwest`, 20 s per probe) as the `ProviderModelProbe`, and `provider_route_support::HarnessRouteSupport`
— the `RouteSupport` port over `tddy_core::provider_route::route_supported`, which names an id that is
no harness as `unknown harness "<id>"` — as the matrix `ListProviderRoutes` answers from
([provider-accounts.md](../../tddy-accounts/docs/provider-accounts.md)). The built `DaemonRuntime` keeps
the one handle privately and exposes it read-only as `DaemonRuntime::credential_vaults()` — the very
registry its services hold open, not a second instance over the same directory whose in-memory open
state would be its own; `tests/accounts_stub_daemon_acceptance.rs` opens a stub user's vault through
it. No `auth_storage` means none of this — no vaults, no accounts entry, `credential_vaults()` is
`None` — see
[auth-service.md § Credential vaults](../../tddy-daemon-auth/docs/auth-service.md#credential-vaults).

`tests/` holds only the suites that exercise this composition — see
[test-placement.md](./test-placement.md).

`tests/session_isolation.rs` proves, over `runtime::build` and the compiled `tddy-tools` binary (resolved
through `tddy-workspace-bins`, so this crate's `Cargo.toml` never names `tddy-tools`), that one session or
project cannot disturb another: a restart over two projects sweeps every dead-owner pointer despite a
corrupt sibling and keeps a live-owned one; a project-home `tddy-tools --mcp` completes `initialize`
and never adopts a dead or live `<repo>/.tddy/session.json`; and two sessions sharing one repo each
reach only their own socket through their `<session dir>/bin/tddy-tools` wrapper, with no
`.tddy/session.json` written into the repo.

## The signing identity

`runtime::build` owns the daemon's one signing identity. In order:

1. The common room, if any, is resolved **once** (`CommonRoomTarget::from_livekit`) together with
   its `CommonRoomPeerRegistry`, before auth — the roster is also where peers' session-token keys
   are read from, so the key directory and peer discovery cannot disagree about whether there is a
   room.
2. `tddy_daemon_auth::load_signing_key` loads — or on first boot generates — the `DaemonSigningKey`,
   against a config whose `tddy_data_dir` the runtime has already pinned. The key is unconditional:
   every daemon signs and verifies session tokens, `github:` block or not — `github:` turns on
   GitHub sign-in, the credential vaults and first-login enrolment, not the identity beneath them.
3. The key directory is `CommonRoomKeyDirectory` over that registry when there is a room, else
   `StandaloneKeyDirectory`. One `SessionTokens` is built from key + directory and passed to
   `build_auth_entries_admitting`, with the host's [first-login admission](#first-login-admission);
   the local socket, `local_token.LocalTokenService` and the session
   host (`DaemonSessionHost::with_session_tokens`) all take their signer from
   `AuthBuildResult::session_tokens`, so every token this daemon mints carries the key it
   advertises.
4. `advertised_signing_key(&key)` becomes the discovery loop's `AdvertisedSigningKey`, published on
   every (re)connection to the common room.

`tests/runtime_signing_identity_acceptance.rs` pins that the key `runtime::build` advertises is the
key it signs with.

## Screen sharing

`runtime::build` registers `screen_sharing.ScreenSharingService` through
`tddy_screen_sharing::build_screen_sharing_entry`, handing the service
`with_credential_vaults(auth_result.credential_vaults.clone())`. With vaults, a session's targets are
`screen-sharing` records in the caller's credential vault, found by the same session-token resolver
the service authenticates with. With no `auth_storage` there are no vaults, no target store, and the
target calls refuse; the host-scoped calls and the bridge paths are unaffected. No key cache is held
by the daemon. See [screen-sharing-service.md](../../tddy-screen-sharing/docs/screen-sharing-service.md).

## App debug tools

`runtime/mount_app_debug.rs` builds the daemon's one `tddy-app-debug` `AppDebug` instance — the
`app_debug_tools:` switch, the operator's session grants, the attached dashboard windows and the
write-ahead audit trail — and shares it three ways: the exec-tool handler
(`RpcHandlers::attach_app_debug`), the settings service (`with_app_debug` below) and the
`app_debug.AppDebugService` entry, registered beside the daemon's other entries so it rides HTTP
`/rpc` and the desktop's IPC bridge. Grants and windows start empty by design: nothing survives a
restart. A daemon built without a way to authenticate builds none, mounts nothing, and neither
reports the section as a status nor accepts it. `RuntimeOptions` may carry the host's native webview
evaluation for the tools (`app_debug_native_evaluator`, `#app-debug` n5) — Tddy Desktop hands
`TauriNativeEvaluator` over, so a desktop window's approved scripts start through the webview;
every other host leaves it unset and the eval routing refuses a desktop window before the operator
is asked. The gate, eligibility, grants, windows and audit
are [tddy-app-debug's](../../tddy-app-debug/docs/architecture.md); the feature is
[app debug tools](../../../docs/ft/coder/app-debug-tools.md).

The settings service carries the section both ways:

- **Report.** `GetConfig` returns the section's stored `enabled` and `project_urls` beside the
  status the tools compute — whether the daemon is eligible, the effective value
  (`enabled && eligible`) and the eligible projects themselves, so the screen can render the
  section only where it applies.
- **Apply.** An `UpdateConfig` carrying the section is handed to `AppDebug::apply_settings`, which
  refuses an agent principal (`permission_denied`) and turning the tools on while no project
  matches (`failed_precondition`, config file unchanged), audits what it accepts, and returns the
  section to persist. Refused updates write no byte of the file. Without attached tools the section
  is neither validated nor adopted — a section update answered with no tools to validate it against
  would be accepted unvalidated, unaudited and unread back.
- **Refuse.** The service built without the tools answers `failed_precondition` naming the missing
  wiring, exactly as an exec-tool call does on a handler nothing was attached to.

## Credential sync

`src/credential_sync.rs` is where `#keyring` 6/9's `tddy_credential_sync::SyncEngine` is actually
assembled — the one crate both halves it needs may not depend on each other (`tddy-credential-sync`
and `tddy-daemon-livekit`), so only the crate that depends on both can join them, the same reason
`common_room_key_directory.rs` lives here. `runtime::build` constructs it inside the same
`if let Some(vaults) = auth_result.credential_vaults.clone()` block that registers
`accounts.AccountsService`, and only when a common room exists at all — regardless of whether
`keyring.group_secret` is set, so a misconfigured deployment still gets a real, journaling engine
that refuses every peer rather than none.

What `credential_sync::build` assembles:

- **The transport key** (`VaultTransportKey::load_or_generate_on`), persisted beside the signing key
  under the same directory `signing_key_path` resolves.
- **`KeyDirectoryIdentityVerifier`**, bridging `#keyring` 1/9's async `KeyDirectory` into
  `tddy_credential_sync::IdentityVerifier`'s synchronous port with the same
  `tokio::task::block_in_place` pattern `LiveKitPeerTransport::block_on` already uses.
- **`SigningPeerTransport`**, wrapping `LiveKitPeerTransport`: it fills in the identity
  `SyncEngine::publish`'s self-advertisement deliberately leaves blank (the engine holds no identity
  of its own — `IdentityVerifier` is verify-only by design) and re-signs the corrected advertisement
  with this daemon's key before it reaches the wire.
- **`EngineSyncStatusSource`**, reading the engine's journal for
  `AccountsServiceImpl::with_sync_status` — the Accounts screen's badge.
- **`run_publish_watch`**, spawned alongside the daemon's other background loops
  (`RuntimeTasks::spawn`), polling the common-room roster for a genuine new arrival and calling
  `SyncEngine::publish` only then — never on a bare tick, so this stays "on join" rather than a
  periodic sweep — gated on exactly one subject currently having an open vault (see
  `tddy-credential-sync`'s own doc, § *Known limitations*, for why).

See [`tddy-credential-sync`'s own doc](../../tddy-credential-sync/docs/credential-sync.md) for the
engine itself — the two admission checks, the wire format, reconciliation and the journal — and
[`livekit-service.md`](../../tddy-daemon-livekit/docs/livekit-service.md) for the transport adapter.

### First-login admission

`first_login_enrolment(config, options)` decides whether this deployment may enrol its first GitHub
login, and hands `build_auth_entries_admitting` the `LoginAdmission` it answers with:

| Host | Outcome |
|---|---|
| `RuntimeHost::Binary` (the `tddy-daemon` binary, under systemd or not) | no admission. `users.yaml` is the installer's (or, supervised, `tddy-supervisor`'s) to write, and an empty one refuses every caller's RPCs |
| `Embedded`, with a config path (`RuntimeOptions::with_config_path`) | `tddy_daemon_auth::FirstLoginEnrolment` over `config.users`, that path, and the OS user this process runs as (`this_process_os_user`, from `getuid`). Unresolvable, `build` fails |
| `Embedded`, no config path, serving GitHub sign-in (`github_auth_flow` is `Some`) to an empty mapping | **`build` refuses**: the operator's first login could never be written down, so every sign-in would appear to work and then be refused by every RPC |
| `Embedded`, no config path, otherwise | no admission |

`config.users` is the `LiveUsers` holder every service built from `config` authorizes through, so the
row enrolled through the admission is the row they all see, with no restart
([daemon-kernel.md](../../tddy-daemon-kernel/docs/daemon-kernel.md#users-the-live-holder-and-first-login-enrolment)).
The enrolment rules themselves are
[`tddy-daemon-auth`'s](../../tddy-daemon-auth/docs/auth-service.md#first-login-enrolment).

`tests/first_login_enrolment_acceptance.rs` drives it end to end on an embedded host: a first device
login from the window authorized at once and written as the only row; a second account refused and
not enrolled; logins over the common room and the agent tool socket not enrolled, and the window's
login still enrolled after each; a server mapping nobody enrolling no one; and the refusal above.

### Integration status, the LiveKit plugin and the Telegram plugin

`runtime::build` creates one `IntegrationStatusBoard` and, from it, one reporter for LiveKit
(`LIVEKIT_INTEGRATION_ID`, labelled "LiveKit"). That reporter is held by the `LiveKitSessionReach`
the session host is built with (`with_session_reach`; the reach shares the host's room registry, so
the rooms it opens are the ones deletion closes) and, cloned, by the common-room discovery loop, so
both report into one entry. The plugin's `session_room.SessionRoomService` entry is registered
beside the daemon's other entries and resolves sessions through the host.

From the same board, `Plugins::open` (`runtime/integrations.rs`) creates Telegram's reporter
(`tddy_telegram::status::TELEGRAM_INTEGRATION_ID`, labelled "Telegram") and reports
`tddy_telegram::status::configured_state` of the `telegram:` block at once — `Disabled`,
`Misconfigured` (enabled with an empty `bot_token`, for which no bot is built) or `Connecting`.
`build_telegram` (`runtime/telegram_wiring.rs`) wraps the bot's `TeloxideSender` in a
`tddy_telegram::status::ReportingSender`, so every send the operator channel makes reports
`Connected` or `Unreachable`, and builds a `TelegramIdentityCheck`. `RuntimeTasks::spawn`
(`runtime/tasks.rs`, `spawn_telegram`) runs that check — `report_bot_identity` over `getMe` — before
the inbound dispatcher starts, in the same task. Every error written to the entry has the bot token
redacted.

The Telegram plugin's `TelegramDaemonHooks` are the daemon's operator channel
(`tddy_daemon_kernel::operator_channel::OperatorChannel`). `runtime/mount_host.rs` installs the same
channel in both places that take it: `DaemonSessionHost::new` (presenter events) and the daemon's
session-notification bus, through `OperatorChannelSubscriber`, beside the `StreamSessionNotifications`
relay. With no bot it installs `NoOperatorChannel` in both. `tddy-daemon` is the one crate besides
Telegram's own that names `tddy-telegram` and `tddy-telegram-control`
(`tddy-daemon-extensions/tests/telegram_is_a_satellite.rs`); `telegram_wiring.rs` reaches the chat-side
coordinators at `tddy_telegram::…` directly.

`DaemonConfigServiceImpl::with_integration_status(board)` serves **`GetIntegrationStatus`**, gated on
the session token exactly like `GetConfig` (`unauthenticated` without a valid one). It lists the
board's entries ordered by id; each carries `id`, `label`, the state, `error` (only for
`UNREACHABLE`), `missing_fields` (only for `MISCONFIGURED`) and `since_unix_ms`, the moment the
integration entered that kind of state. A service built without a board answers
`failed_precondition`. The method is served here, not by the integration, so it stays readable when
the integration is the thing that is down. `runtime::spawn_common_room_discovery_task`, the
embedder's entry, has no board and reports on a private one nobody reads.

### The declared sign-in flow

`GET /api/config` (`server.rs`, set from `main.rs`) and `DaemonConfigService.GetClientConfig`
(`daemon_config_service.rs`) both carry `auth_flow` from `tddy_daemon_auth::auth::github_auth_flow`:
`"redirect"`, `"device"`, or absent for a daemon that serves no GitHub sign-in. One function feeds
both paths, so a browser and the desktop's webview are told the same flow.

### `common_room_key_directory` — the fleet's `KeyDirectory`

The adapter between `tddy_daemon_auth_session_tokens::KeyDirectory` (an auth-owned trait) and the opaque
`AdvertisedSigningKey` strings `tddy-daemon-livekit` carries. It can live in no other crate:
`tddy-daemon-livekit`'s `dependency_boundary_unit` forbids it from reaching auth, and this is the
crate that depends on both — which is why `unbundle_endpoint`'s closed module list admits it, and
why this crate depends on `ed25519-dalek` directly (to decode SPKI).

- **Resolution.** `public_key_for(kid)` asks the registry for **every** candidate advertised under
  that id and keeps the one whose decoded SPKI hashes to it (`KeyId::of(key) == kid`). A participant
  re-advertising a genuine id with other bytes therefore cannot shadow the real key, and a
  malformed or mismatched advertisement is refused, never cached.
- **Learned keys are remembered across `CommonRoomPeerRegistry::clear`**, which discovery runs
  every time its room connection ends. Safe, because an id is a digest of its key: a remembered
  answer can never become a wrong one. Without it every peer token — a 24 h split-agent credential
  included — would be refused while this daemon reconnects. The cache grows by one entry per peer
  identity ever verified.
- **The trade is revocation.** A learned key is never evicted for the life of the process, so a
  peer that left the room, a removed host, or a compromised key keeps having new tokens accepted
  until this daemon restarts. There is no expiry and no revocation list.
- **It never waits.** Every answer comes from memory — the registry snapshot or the learned cache —
  which is what `DirectorySessionTokenVerifier::verify_now`'s single poll requires of a directory.
- **Only participants the identity rule admits are in the registry** — see
  [`tddy-daemon-livekit`](../../tddy-daemon-livekit/docs/livekit-service.md) § Signing keys.

## Local Unix socket

`local_socket_server.rs` is a **multi-service** tonic server: production clients such as
`tddy-sandbox-app` dial `session.SessionService` and `local_token.LocalTokenService` here, alongside
every other service the stack registered for local callers.

`tests/local_socket_family_wiring_acceptance.rs` is the guard on what `runtime.rs` actually hands
the socket. It builds the binary runtime with `runtime::build(…, RuntimeOptions::for_binary(SpawnBackendChoice::ForkedWorker))`,
starts it, dials the Unix socket it assembled in a temp dir, and calls one method of each of the
session, Project, Catalog, ExecTool and PR-stack families, and asserts that each is answered by its
handler rather than by the transport's `Unimplemented`. The token-bearing calls carry a token no
daemon issued, so the handler's own first check is what answers, without depending on any session
or project existing. `local_socket_reachability_acceptance.rs` reads `local_socket_server.rs` as text,
and `local_token_uds.rs` mounts services it builds for itself; neither sees `runtime.rs`'s wiring.

## Per-user daemon sockets

A tool session reaches the daemon over one unix socket per OS user — the hooks, `tddy-tools notify`,
the tool server and the host-session services (`github_token`, `spawn_conversation`) all on the same
one ([daemon kernel § Per-OS-user sockets](../../tddy-daemon-kernel/docs/daemon-kernel.md#per-os-user-sockets-owner_socket-agent_tool_sockets),
[session identity](../../tddy-session-lifecycle/docs/session-identity.md)).

- **Placement** (`runtime/build_context.rs`): an embedded host gets `AgentToolSocketPlacement::Embedded`
  — a socket of its own instance, bound by `AgentToolSockets` on the first session like any other;
  the binary gets `Supervised` when `TDDY_USERS_FILE` is set — `tddy-supervisor` started it — and
  `PerOsUser` otherwise, binding `<data dir>/run/<user>/daemon.sock` itself.
- **Adoption** (`runtime/mount_host.rs`): `runtime::build` reads the `user.<os user>` listeners the
  supervisor handed over through `agent_tool_sockets::adopt_user_sockets_from_environment()`
  **before** the local socket server adopts its own listener, because adopting it clears the
  `LISTEN_*` variables, and gives them to `AgentToolSockets::adopt_inherited`. The daemon serves an
  inherited socket where it is and never binds, replaces or removes it.
- **Host sessions on the same socket**: the host is built with
  `with_host_sessions_merged(options.host != RuntimeHost::Embedded)`. For a binary host that serves the
  host-session service on the per-user daemon sockets (`HostSessionSockets::serve_on`); an embedded
  host serves the roster alone on its instance's agent-tool socket, so it keeps binding its own host-session sockets
  (`<data dir>/run/<user>/host.sock`).

See [host sockets](../../tddy-supervisor/docs/host-sockets.md) for the supervisor's half.

## Where subsystems live

| Coordinate | Crate / doc |
|---|---|
| `session.SessionService` | [tddy-session-lifecycle](../../tddy-session-lifecycle/docs/session-service.md) |
| `project.ProjectService` | [tddy-projects](../../tddy-projects/docs/project-service.md) (trait, adapter); handler [tddy-daemon-rpc](../../tddy-daemon-rpc/docs/architecture.md) |
| `catalog.CatalogService` | [tddy-daemon-rpc](../../tddy-daemon-rpc/docs/catalog-service.md) (trait, adapter, handler) |
| `exec_tools.ExecToolService` | [tddy-tool-engine](../../tddy-tool-engine/README.md) (trait, adapter); handler [tddy-daemon-rpc](../../tddy-daemon-rpc/docs/architecture.md) |
| `demo_vm.DemoVmService` | [tddy-demo-vm-service](../../tddy-demo-vm-service/docs/demo-vm-service.md), over [tddy-vm](../../tddy-vm/README.md); built by `runtime/mount_demo_vm.rs` |
| `local_token.LocalTokenService` | [tddy-daemon-auth](../../tddy-daemon-auth/README.md) |
| `work_queue.WorkQueueService` | [pr-stack-service.md](./pr-stack-service.md) |
| Host, worktree, … | Each crate's own service doc (see sibling packages) |

There is **no** `connection.ConnectionService` and no `connection.proto`.
