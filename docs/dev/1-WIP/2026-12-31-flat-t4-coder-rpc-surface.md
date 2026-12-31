# flat-t4 n54b: the coder is handed its RPC surfaces (#flat-t4 54b)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- What a coder run serves on its gRPC port, over stdio, on `--web-port` and in its LiveKit room is assembled by the binary,
  behind one port, `RpcSurfaces`. `tddy-coder` says which presenter, which session entries and which sign-in; the wiring
  builds the services.
- `tddy-coder` then names no implementation of `tddy-service` or `tddy-github`, tests included. The generated protocol
  comes from `tddy-service-interface`.
- No behaviour changes. Every transport serves the services it serves today, in today's order. No authentication or
  identity check is edited, moved or repeated: the file that holds them, `tddy-service/src/token_service.rs`, is not touched.

## Rows cut

| Row | From | To |
|---|---|---|
| P79 | `tddy-coder` | `tddy-github` |
| P80 | `tddy-coder` | `tddy-service` |

## Boundaries

- Classes touched: `tddy-coder` (deep module); `tddy-coder-cli` (wiring); `tddy-livekit-compat-tests` (wiring, tests only).
  No class changes, no new package.
- New edges: `tddy-coder` -> `tddy-service-interface` (interface; a dev edge today); `tddy-coder-cli` -> `tddy-github`,
  `tddy-tui`. `tddy-coder-cli/Cargo.toml` names `tonic = "0.12"`, as `tddy-coder` and `tddy-service` do. No crate is new to
  the repository.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Not touched: `tddy-service`, `tddy-github`, `tddy-daemon-auth`, `tddy-tui`; `tddy-spawn`, `tddy-supervisor`,
  `tddy-remote-shell`; the CLI flags, `config.rs`, the wire; `terminal_session_service.rs` (P82).
- Size (`lines.py`, production / tests):

| Package | Now | After, about |
|---|---|---|
| `tddy-coder` | 6,735 / 8,210 | 6,600 / 8,260 |
| `tddy-coder-cli` | 360 / 3,311 | 500 / 3,560 |
| `tddy-livekit-compat-tests` | 0 / 5,264 | 0 / 5,267 |

  Treatment: none. `run.rs` is an open code issue; this takes roughly 170 lines out of it.

## Placement

**Streak:** `#flat-t4`, node 54b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/coder-rpc-surface`
**Why standalone:** what it needs, `RunEngines` and `wire_engines`, landed with #1627.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared |
|---|---|
| #1620 (n52, draft; planned edits) | `Cargo.lock` only |
| #1625 (n48, ready) | `Cargo.lock` only |
| #1628 (n33, draft; planned edits) | `Cargo.lock` only. It moves `SessionTokens`, which a coder does not hold. `TokenProvider` is the subject both touch: see `## Decisions` |
| #1629 (n41, draft; planned edits) | `Cargo.lock` only. It leaves P79 to this node by name. It edits `tddy-github/api`; this node uses nothing from there |

None of the four cuts a row of `tddy-coder`.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P79.json` and `P80.json`, so `guard_test` fails on exactly those two edges until
`/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1.
**Greenable independently:** yes. Not beside another node that edits `run.rs`.
**Blocks:** n54c coder-tui (P84).

## Plan

### 1. The port: new `packages/tddy-coder/src/rpc_surfaces.rs`

Beside the crate's other consumer-owned ports (`SessionParticipantHost`, `SessionBuildServer`):

```rust
/// Opens one view of the run's presenter: its state so far, its live events, its intents. `None`: no presenter answers.
pub type PresenterViews = Arc<dyn Fn() -> Option<tddy_core::ViewConnection> + Send + Sync>;

/// What reads each chunk a served terminal writes.
pub type TerminalOutputHook = Arc<dyn Fn(&[u8]) + Send + Sync>;

/// The presenter a gRPC port serves.
pub struct GrpcSurface {
    pub views: PresenterViews,
    pub mouse: bool,
    /// A daemon run's raw channels, for `PresenterObserver` and `PresenterIntent`. `None` serves neither.
    pub channels: Option<PresenterChannels>,
}
pub struct PresenterChannels {
    pub events: tokio::sync::broadcast::Sender<tddy_core::PresenterEvent>,
    pub intents: std::sync::mpsc::Sender<tddy_core::UserIntent>,
}

/// What a room participant serves.
pub struct RoomSurface {
    pub views: PresenterViews,
    pub mouse: bool,
    pub on_terminal_output: TerminalOutputHook,
    /// The `token.TokenService` of this room. `None` serves none.
    pub token_service: Option<ServiceEntry>,
    /// The session's own coordinates.
    pub session: Vec<ServiceEntry>,
}

/// The GitHub sign-in a web surface serves. It carries a client secret, so it has no `Debug`.
pub enum WebSignIn<'a> {
    /// The in-memory stub. With a `callback_url` it sends the browser straight back there.
    Stub { client_id: &'a str, codes: Option<&'a str>, callback_url: Option<String> },
    /// The redirect flow of a confidential client.
    Confidential { client_id: &'a str, secret: &'a str, redirect_uri: String },
}

/// The RPC surfaces of a run, one per transport, implemented by the binary's wiring.
pub trait RpcSurfaces: Send + Sync {
    fn grpc(&self, surface: GrpcSurface) -> tonic::service::Routes;
    fn stdio(&self, views: PresenterViews) -> Arc<dyn RpcService>;
    /// The sign-in holds no session-token signer: it completes no login and accepts no token.
    fn web(&self, sign_in: Option<WebSignIn<'_>>, token_service: Option<ServiceEntry>) -> MultiRpcService;
    fn room(&self, surface: RoomSurface) -> MultiRpcService;
    /// `entries`, and a reflection entry that lists them.
    fn session(&self, entries: Vec<ServiceEntry>) -> MultiRpcService;
}
```

`RunEngines` gains `pub surfaces: Arc<dyn RpcSurfaces>`, not an `Option`: a run without surfaces does not compile.

One method of `SessionParticipantHost` changes its result:

| Now | Then |
|---|---|
| `fn token_provider(&self, api_key: &str, api_secret: &str, ttl: Duration) -> Result<Arc<dyn tddy_service::TokenProvider>, String>` | `fn open_token_service(&self, api_key: &str, api_secret: &str, ttl: Duration) -> Result<tddy_rpc::ServiceEntry, String>` |

"Open" is the property `TokenServiceImpl::unauthenticated` is named for, so a call site still says it. The default still
refuses, with today's words: `no room transport is wired into this build; cannot mint room tokens`.

### 2. The wiring: `tddy-coder-cli`

New `src/rpc_surfaces.rs`, `pub struct ServiceSurfaces { fs }` with `new(fs: Arc<dyn tddy_fs::Fs>)`, implements the port.
`wire_engines` puts it in `RunEngines`, so `tddy-demo` gets it without an edit.

| Method | Serves, in this order |
|---|---|
| `grpc` | `TddyRemoteServer` over `TddyRemoteService::with_view_factory`; with channels, `PresenterObserverServer` and `PresenterIntentServer`; `TerminalServiceServer` over `TerminalServiceVirtualTui::new(PresenterVirtualTuis)` |
| `stdio` | `proto::remote::TddyRemoteServer` over `TddyRemoteService::with_view_factory` |
| `web` | `test.EchoService`; `token_service`, if any; `auth.AuthService`, if any; `reflection_entry_from` the names before it |
| `room` | `terminal.TerminalService` over `with_output_hook`; `token_service`, if any; `LoopbackTunnelService`; `session`; then `session_view_adapter_surface`, which adds `TddyRemote`, `AcpService` and the reflection |
| `session` | the entries; `reflection_entry_from` their names |

- `auth.AuthService` is `AuthServiceServer::new(AuthServiceImpl::new(provider))`, the unsigned constructor, as today. The
  provider is `StubGitHubProvider::new_with_callback`, or `::new("https://github.com", ..)` without a callback, with
  `register_code_mappings`; or `RealGitHubProvider::new`.
- `LiveKitParticipantHost::open_token_service` wraps today's `GeneratorTokenProvider` in
  `TokenServiceServer::new(TokenServiceImpl::unauthenticated(..))` under `token.TokenService`.
- Both files hold composition only.

### 3. `tddy-coder`: every use of the two crates

From `grep -rnE "tddy_github|tddy_service(::|;| )" packages/tddy-coder --include=*.rs`: 73 lines, none in `tests/`.

| Row | Place | Uses | Becomes |
|---|---|---|---|
| P79 | `run/web_serving.rs` `build_auth_service_entry` | `StubGitHubProvider::{new, new_with_callback, register_code_mappings}`, `RealGitHubProvider::new` | `web_sign_in(args) -> Option<WebSignIn<'_>>`, a value |
| | the same, `auth_service_entry_for` | `GitHubOAuthProvider`, `AuthServiceImpl::new`; P80: `AuthServiceServer` | goes to the wiring |
| P80 | `participant_host.rs` | `TokenProvider` | step 1 |
| | `run.rs` `HostTokenProvider`, `token_provider_from_args` | `TokenProvider` | the newtype goes; `token_service_from_args(args, host) -> anyhow::Result<ServiceEntry>` |
| | `run.rs`, web blocks of `run_daemon` and `run_full_workflow_tui` | `TokenServiceImpl::unauthenticated`, `TokenServiceServer`, `EchoServiceServer`, `EchoServiceImpl` (2 each), `reflection_entry_from` (2 each) | the two blocks are the same code; one function `web_rpc_router(args, host, surfaces)` in `web_serving.rs`, over `surfaces.web(..)` |
| | `run.rs` `run_daemon`, gRPC | `PresenterObserverService`, `PresenterIntentService`, `TddyRemoteService`, `TerminalServiceVirtualTui`, their tonic servers | `Server::builder().add_routes(..)` with `surfaces.grpc(..)`; `Routes::default()` without a presenter, which is what `add_optional_service(None)` builds |
| | `run.rs` `run_full_workflow_tui`, gRPC | `TddyRemoteService`, `TerminalServiceVirtualTui`, their tonic servers | `surfaces.grpc(..)`, `channels: None` |
| | the same, `--stdio` | `proto::remote::TddyRemoteServer`, `TddyRemoteService` | `surfaces.stdio(..)` |
| | `run.rs`, room of `run_daemon` | `TerminalServiceServer`, `LoopbackTunnelServiceServer`, `LoopbackTunnelServiceImpl`, `session_view_adapter_surface` | `surfaces.room(..)`, **`token_service: None`**, with or without API credentials, as today |
| | `run.rs`, room of `run_full_workflow_tui` | the same, `TokenServiceImpl::unauthenticated`, `TokenServiceServer` | `surfaces.room(..)`, `token_service: Some(..)` only with API credentials, as today |
| | `livekit_terminal.rs` | `TerminalServiceVirtualTui::with_output_hook` | goes to the wiring; the function returns the hook and the two ends of the metadata channel |
| | the same | `CodexOAuthSession`, `CodexOAuthSessionState`, `CodexOAuthPending`, `codex_oauth_scan::{append_terminal_scan_buffer, scan_codex_oauth_from_buffer}` | `tddy_service_interface::` |
| | `session_participant/mod.rs` `spawn_session_participant_with` | `reflection_entry_from` | `opts.surfaces.session(entries)` |
| | `session_participant/activity_service.rs` (4, and 3 in its unit tests) | `proto::activity`, `session_activity::ACTIVITY_SERVICE` | `tddy_service_interface::`; the `From` for the wire record is implemented there |
| | `session_participant/exec_tool_service.rs` | `proto::exec_tools` | `tddy_service_interface::` |
| | `acp_host.rs` | a comment | its path |

Callers of what changes:

- `SessionParticipantOptions` gains `pub surfaces: Arc<dyn RpcSurfaces>`. Literals: `tests/participant_host_port.rs`;
  `tddy-livekit-compat-tests`: `coder_serves_connection_service_from_participant.rs` (2),
  `coder_publishes_session_metadata_to_participant.rs`, each with `tddy_coder_cli::ServiceSurfaces`.
- `RunEngines` is built in `wire_engines` alone and taken apart in `run_daemon` and `run_full_workflow_tui`.
- `token_provider` has one implementor, `LiveKitParticipantHost`. `NoParticipantHost` and the `RecordingHost` of
  `participant_host_port.rs` take the default.
- The three comments "Unauthenticated on purpose" say why **that** call site may be open. They stay at the call sites.

`BUILD.bazel` drops `tddy-service` and `tddy-github` and moves `tddy-service-interface` to `deps`; `Cargo.toml` the same.

### 4. Suites

No suite moves.

- `run.rs` `standalone_auth_flow_declaration_tests` (5) ask `web_sign_in(args).is_some()`. Their assertions stay.
- `tests/participant_host_port.rs` hands over a `RpcSurfaces` whose `session` returns the entries; the rest is `unreachable!`.
- New in `participant_host.rs`: `NoParticipantHost` refuses `open_token_service`, with the words above.
- New `tddy-coder-cli/tests/rpc_surfaces_acceptance.rs`, over the real services, no LiveKit server and no process:
  - `web`: the exact `service_names()` with nothing, with a sign-in, with a token service, with both;
  - `room`: the exact names without a token service (a daemon's room) and with one;
  - the web sign-in completes no login: `ExchangeCode` with a registered stub code is `FailedPrecondition`;
  - the web sign-in sends the browser to the stub's `callback_url`;
  - `LiveKitParticipantHost::open_token_service`, for generate and refresh: `daemon-udoo` and the bare `evil-host` are
    `PermissionDenied`; `web-alice` is minted, for the lifetime asked for.
- Unchanged, and the check of the other transports: `tddy-e2e/coder` (gRPC and stdio), `tddy-e2e/livekit` (the room's
  terminal), `web_bundle_acceptance.rs`, `livekit_start_acceptance.rs`.

### 5. Lock and docs

- `Cargo.lock` through `//:crates_repin`, never by hand.
- At wrap: `packages/tddy-coder/docs/participant-host.md` (`token_provider`, `RunEngines`); the measurement in
  `packages/tddy-coder/docs/code-issues/oversized-file-run.md`;
  `docs/dev/todo/2026-12-31-flat-t4-coder-rows-left.md` (this item goes, seven rows are left, coder-tui changes as under
  `## Follow-up`); `packages/tddy-service-interface/docs/architecture.md`, which says `TokenProvider` and
  `SessionTokenAuthenticator` are in that crate. They are not yet.

## What must stay exactly as it is

The reviewer's list.

- `TokenServiceImpl::mint`: the authenticator where there is one, then the reserved `daemon-` prefix, then the identities
  peer discovery could take for a daemon. For both methods.
- The coder's three registrations are open, for the reasons at their call sites; the identity refusals apply to them.
- A daemon run serves no `token.TokenService` in its room. A TUI run does, only with API credentials.
- The coder's `auth.AuthService` has no signer: no login completes, every token is rejected.
- A host with no room transport refuses to mint, by name, and that error ends the run as today.
- A client id without a secret registers no sign-in, and `/api/config` declares none.

## Decisions

- **One PR for both rows.** P79 alone is about 30 lines, and its one function also names `AuthServiceServer`, a P80 use.
  Split, the first PR would build a port for the sign-in that the second one folds into `web`. Together it is about 20 files,
  most of the diff being deletions in `run.rs`.
- **One method per transport, not one per service.** A port with `echo()`, `token()`, `reflection()` would leave the assembly
  in `run.rs` and give it eight methods. What differs between transports is which services they carry, and that is composition.
- **The port belongs to `tddy-coder`**, as #1627 decided for the build server: its shape is the coder's, and it names
  `tddy_core::ViewConnection`, which an interface may not.
- **`TokenProvider`: this node stops needing it, and does not move it.** `tddy-coder` used it only to carry a provider from
  the host to the service. The host now hands over the finished service, so provider and gate are joined in one place, by the
  wiring, which may name `tddy-service`.
  - **Its home is `tddy-service-interface`**, with `SessionTokenAuthenticator`, both without behaviour. n33b (P104) moves
    them: after this node `tddy-daemon-auth` is the last deep module that names either, and it needs both in the signature of
    its gated mint. Moving them here would edit `token_provider.rs`, `auth.rs`, `mapped_login.rs` and several suites, cut no
    row, and collide with #1628, which edits two of those files.
  - Rejected: a contract of its own, for one trait with two methods; `tddy-daemon-auth/session-tokens` of #1628, since a room
    token is not a session token and the coder's wiring would then depend on a daemon library.
- **The open and the gated mint stay two constructors.** n33b's port must take the gate as a required argument. This node
  gives it no shared function with an `Option` for the gate.
- **The sign-in is a value, not `GitHubAuthPort`.** That port of `tddy-github/api` builds a signed service only, and it has a
  `Public` choice the coder never registers. An unsigned method on it would touch the daemon's port and its stand-ins for one
  caller. As a value, the five unit tests need no stand-in.
- **`callback_url` stays optional.** Both callers of `web` have a `--web-port`, so production always has one; the unit tests
  do not. Dropping the case would be a behaviour change to argue separately.
- **The surfaces use the filesystem `wire_engines` is given**, not the run's. Both binaries pass `DiskFs` to both.
- **Contract self-review:** each of the 73 lines has a row in step 3, and each is in `tddy-service-interface`, becomes a value
  or goes to the wiring. No row cascades. No new `Option` stands for a missing injection. Nothing was built.

## Follow-up

- **n54c coder-tui** (P84): smaller than the node map had. `PresenterVirtualTuis`, all three uses, leaves with this node, so
  no `VirtualTuis` factory is needed. What is left is `run_event_loop` and `disable_raw_mode`.
- **n33b daemon-auth-token-service** (P104): moves `TokenProvider` and `SessionTokenAuthenticator`, as above.

## TODO

- [x] Create changeset
- [x] Contract commit: delete `P79.json` and `P80.json`
- [ ] 1. the port
- [ ] 2. the wiring
- [ ] 3. the callers in `tddy-coder`, and the three literals in `tddy-livekit-compat-tests`
- [ ] 4. suites; guard green; scoped builds and tests quoted in the PR
- [ ] `/validate-changes`, then `/pr-wrap`
