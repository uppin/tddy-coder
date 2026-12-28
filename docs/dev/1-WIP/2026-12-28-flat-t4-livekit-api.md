# Flat dependencies, tranche 4 node 7: `tddy-livekit/api` and the edges into LiveKit, Telegram and the session catalog

**Type**: Refactor
**Complexity**: 5/5

## Responsibility

Nine deep → deep edges go. Each caller ends up depending on an `:api` (values, errors, port traits), and the
program's wiring passes in the implementation:

- **`tddy-livekit/api`** (new). It holds the LiveKit vocabulary: the frame and payload limits, the JWT TTL,
  `TokenGenerator` (a value that signs its own JWT, with no I/O and no state), `tddy_room_options`, `BroadcastError`,
  and one port, `LiveKitTransport`, together with the handle traits it returns. The participant, the RPC client, the
  broadcast publisher, the room-metadata and roster HTTP clients, and the webrtc pin all stay in `tddy-livekit`, behind
  the port. `tddy-daemon` and the three screen-share `whole/` mains inject `tddy_livekit::SdkLiveKitTransport`.
- **`tddy-session-catalog/api`** (new). It holds the `BuildCatalogProvider` port, the catalog value types and a
  `SessionCatalogs` port over the SQLite catalog. `tddy-bsp` gets the catalog passed in and no longer registers into
  the global itself.
- **Telegram**. The stateful coordinators, the elicitation formatting and the GitHub-link store move from
  `tddy-telegram` into `tddy-telegram-control`, their only deep consumer. They depend on nothing in `tddy-telegram`
  apart from its api. `tddy-telegram` keeps the teloxide transport and status. `InMemoryTelegramSender` (a recording
  double) moves into `tddy_telegram_api`.
- **Test-only rows**. The tests switch to the api values. Two LiveKit suites of `tddy-worktree-service` join a real
  server through a real `LiveKitParticipant`, so they move to a new tests-only wiring part.

## Rows cut

P53 tddy-bsp→tddy-session-catalog · P117 tddy-daemon-livekit→tddy-livekit · P240 tddy-screenshare→tddy-livekit ·
P360 tddy-telegram-control→tddy-telegram · T5 tddy-daemon-auth→tddy-daemon-livekit · T26 tddy-screen-sharing→tddy-livekit ·
T29 tddy-session-files→tddy-livekit · T53 tddy-worktree-service→tddy-daemon-livekit · T54 tddy-worktree-service→tddy-livekit

## Boundaries

- No behaviour change, and no test weakened. Error and log texts stay byte-identical.
- Out of scope: other rows of the same crates (T9, T31, T33, T52, P69, P81, P119, ...). Where a call site of a
  changed constructor sits in a crate that keeps such a row, it is edited, and the edit adds no edge (see Plan C6).
- Size: `tddy-telegram-control` goes from 5,997 to about 6,950 production lines, under the 10,000 limit. The other
  targets shrink or barely grow.

## Dependencies

None. Rule: before every push, the branch must contain `origin/master`'s tip (merge or rebase it in).

## Plan

Signatures are copied from master `3a74e1348`. The paths are the ones callers write. `L` = file:line.

### A. Values (T26, T29, part of T54, start of P117)
A1. Create `packages/tddy-livekit/api/{BUILD.bazel,lib.rs,mod.rs}`, built like `packages/tddy-screenshare/api`:
`tddy_rust_api(crate_name = "tddy_livekit", crates = ["anyhow","livekit","livekit-api","tokio"], proc_macro_crates =
["async-trait"], deps = ["//packages/tddy-rpc","//packages/tddy-service-interface"])`. Set `has_api = True` in
`packages/tddy-livekit/BUILD.bazel`, and add `pub use tddy_livekit_api::api;` to `src/lib.rs`. Callers write
`tddy_livekit_api::api::X`, or `tddy_livekit::X` through the re-exports kept below.
A2. Move these into `mod.rs`, verbatim, with their unit tests. Each old site keeps `pub use crate::api::…`, so the
old paths still resolve:
`pub const MAX_CHUNK_FRAME_BYTES: usize = 60_000;` (chunking.rs:31) ·
`pub const MAX_BROADCAST_PAYLOAD_BYTES: usize = 8 * 1024;` (broadcast.rs:22) ·
`pub enum BroadcastError { PayloadTooLarge{bytes,limit}, Publish(String) }` with its Display and Error impls
(broadcast.rs:26-49, std only) ·
`pub const DEFAULT_LIVEKIT_JWT_TTL_SECS: u64 = livekit_api::access_token::DEFAULT_TTL.as_secs();` (token.rs:15) ·
`pub struct TokenGenerator` with `new(api_key: String, api_secret: String, room: String, identity: String, ttl:
Duration) -> Self`, `generate(&self) -> Result<String, AccessTokenError>`, `generate_for(&self, room: &str, identity:
&str) -> Result<String, AccessTokenError>`, `ttl(&self) -> Duration` and `time_until_refresh(&self) -> Duration`
(token.rs:18-77, which uses only `livekit_api`) ·
`pub fn tddy_room_options(ice_gathering: ContinualGatheringPolicy) -> RoomOptions` (room_options.rs:20) ·
`pub use livekit::prelude::RoomOptions; pub use livekit::webrtc::prelude::ContinualGatheringPolicy;` (lib.rs:46-47).
A3. T26: `screen_sharing_service_tests.rs:1398` → `tddy_livekit_api::api::DEFAULT_LIVEKIT_JWT_TTL_SECS`. In
`tddy-screen-sharing/BUILD.bazel:19`, the dev_dep `//packages/tddy-livekit` → `//packages/tddy-livekit/api`. Remove
the `tddy-livekit` entry from its Cargo.toml:56 (an `:api` has no manifest; its crates already come through the
parent).
A4. T29: `tddy-session-files/tests/context_file_frames_unit.rs:15` → `use tddy_livekit_api::api::MAX_CHUNK_FRAME_BYTES;`.
BUILD.bazel:22 dev_dep → `/api`, and remove the entry at Cargo.toml:67. Doc comment context_files.rs:68: update the path.

### B. `LiveKitTransport` port (P117, P240)
B1. In `tddy_livekit_api::api` (`#[async_trait]`, object-safe; `Room`, `LocalParticipant`, `ParticipantIdentity`,
`RoomEvent` and `RoomError` come from `livekit::prelude`; `RpcService` and `RpcClientTransport` come from
`tddy_rpc`, re-exported at tddy-rpc/src/lib.rs:16-17 and :23; `LiveKitRoomInfo` comes from
`tddy_service_interface::proto::livekit`, lib.rs:60/:104):
- `trait BroadcastPublishing: Send+Sync { async fn publish(&self, payload: &[u8]) -> Result<(), BroadcastError>; }`
  replaces `BroadcastPublisher::publish(&self, payload: &[u8]) -> Result<(), BroadcastError>` (broadcast.rs:119).
- `trait JoinedRoom: Send` replaces `JoinedParticipant<S>` (participant.rs:367) and has these methods:
  `fn identity(&self) -> String` (L375) · `fn broadcast_on(&self, topic: String) -> Arc<dyn BroadcastPublishing>`
  (L388 `broadcast_on(&self, topic: impl Into<String>) -> BroadcastPublisher`) ·
  `async fn serve(self: Box<Self>, shutdown: Arc<AtomicBool>)` (L398 `serve(self, shutdown: Arc<AtomicBool>)`).
- `trait ConnectedRoom: Send` replaces a connected `LiveKitParticipant<S>` and has these methods:
  `fn room(&self) -> &Room` (L352) · `fn metadata_publish_lock(&self) -> Arc<tokio::sync::Mutex<()>>` (L357) ·
  `async fn run(self: Box<Self>)` (participant/serve.rs:35 `run(mut self)`).
- `trait RoomMetadataWriter: Send+Sync` has `create_with_metadata(&self, room: &str, metadata: &str) ->
  anyhow::Result<()>` (room_metadata.rs:52) and `set_metadata(&self, room: &str, metadata: &str) -> anyhow::Result<()>`
  (room_metadata.rs:68).
- `trait RoomRosterReader: Send+Sync { async fn list_rooms(&self) -> Result<Vec<LiveKitRoomInfo>, String>; }`
  (room_roster.rs:59).
- `trait BidiStreamSend: Send { async fn send(&mut self, request_bytes: Vec<u8>, end_of_stream: bool) -> Result<(),
  Status>; }` replaces `BidiStreamSender::send` (client.rs:357).
- `trait LiveKitTransport: Send+Sync`. Each method names the function it replaces:
  1. `fn pin_webrtc_runtime(&self)`: `pin_webrtc_runtime()` (webrtc_runtime.rs:31).
  2. `async fn join(&self, url: &str, token_generator: &TokenGenerator, service: Arc<dyn RpcService>, room_options:
     RoomOptions, metadata_watch: Option<watch::Receiver<String>>) -> anyhow::Result<Box<dyn JoinedRoom>>`:
     `LiveKitParticipant::<S>::join(url, token_generator, service: S, room_options, metadata_watch,
     codex_oauth_watch: Option<Watched>, projects_registry_dir: Option<Watched>)` (participant.rs:307). It passes
     `None, None`, as every daemon-livekit caller does today.
  3. `async fn connect(&self, url: &str, token: &str, service: Arc<dyn RpcService>, room_options: RoomOptions) ->
     Result<Box<dyn ConnectedRoom>, livekit::RoomError>`: `LiveKitParticipant::connect(url, token, service: S,
     room_options, codex_oauth_watch, projects_registry_dir) -> Result<Self, livekit::RoomError>`
     (participant.rs:145). It passes `None, None`.
  4. `fn spawn_local_participant_metadata_watcher(&self, rx: watch::Receiver<String>, local: LocalParticipant,
     metadata_publish_lock: Arc<tokio::sync::Mutex<()>>) -> tokio::task::JoinHandle<()>` (participant.rs:64).
  5. `fn rpc_client(&self, room: Arc<Room>, target: ParticipantIdentity) -> Arc<dyn RpcClientTransport>`:
     `LiveKitRpcClientFactory::for_room(room)` (client_factory.rs:61) followed by `.client(target) -> RpcClient`
     (L87). `RpcClient` already implements `RpcClientTransport` (client.rs:304).
  6. `fn start_bidi_stream(&self, room: Arc<Room>, target: ParticipantIdentity, events:
     mpsc::UnboundedReceiver<RoomEvent>, service: &str, method: &str) -> Result<(Box<dyn BidiStreamSend>,
     mpsc::Receiver<Result<Vec<u8>, Status>>), Status>`: `RpcClient::new_shared(room, target, events)` (client.rs:50)
     followed by `start_bidi_stream(&self, service, method)` (L261). The impl returns an owning sender
     (`OwnedBidiStreamSender { client: RpcClient, … }`; derive `Clone` on `RpcClient`, client.rs:31). Its `send` and
     `BidiStreamSender::send` (L357-380) share one private helper.
  7. `fn room_metadata(&self, url: &str, api_key: &str, api_secret: &str) -> Arc<dyn RoomMetadataWriter>`:
     `RoomMetadataClient::with_api_key(url: &str, api_key: &str, api_secret: &str) -> Self` (room_metadata.rs:39).
  8. `fn room_roster(&self, ws_url: &str, api_key: &str, api_secret: &str) -> Result<Arc<dyn RoomRosterReader>,
     String>`: `LiveKitRoomRoster::from_ws_url(..) -> Result<Self, ServerApiUrlError>` (room_roster.rs:35), mapped
     with `.to_string()` as at livekit_rooms_stream.rs:101.
B2. `tddy-livekit/src/transport.rs` adds `pub struct SdkLiveKitTransport;`, which implements every trait above by
calling the replaced function. Also add the impls for `BroadcastPublisher`, `JoinedParticipant<Arc<dyn RpcService>>`,
`LiveKitParticipant<Arc<dyn RpcService>>`, `RoomMetadataClient` and `LiveKitRoomRoster`. Add
`pub use transport::SdkLiveKitTransport;` in lib.rs.

### C. `tddy-daemon-livekit` uses only the port (P117)
C1. In BUILD.bazel:17 and Cargo.toml:41, replace `tddy-livekit` with `//packages/tddy-livekit/api`. The crates it
uses come through the parent manifest; `livekit` is already a direct dependency (Cargo.toml:20).
C2. Values: lib.rs:95-101,128,226-230 · poll.rs:354 · session_activity_frame_acceptance.rs:10 ·
room_tokens.rs:8 · session_admission_service.rs:22 · common_room_supervisor.rs:359-364 · discovery_loop.rs:323 →
`tddy_livekit_api::api::{ContinualGatheringPolicy, MAX_CHUNK_FRAME_BYTES, MAX_BROADCAST_PAYLOAD_BYTES, TokenGenerator,
DEFAULT_LIVEKIT_JWT_TTL_SECS, tddy_room_options}`. Also the `tddy_room_options` calls at registry.rs:450,
rejoin.rs:114, terminal_exposure.rs:77 and metadata_publish.rs:87.
C3. Delete the re-export at lib.rs:87 (`pub use tddy_livekit::room_connector::LiveKitRoomConnector;`).
`tddy-daemon/src/livekit_host_ports.rs:16` becomes `use tddy_livekit::room_connector::LiveKitRoomConnector;`
(`pub mod room_connector;` is at tddy-livekit/src/lib.rs:15). Move `//packages/tddy-livekit` in
`tddy-daemon/BUILD.bazel` from dev_deps (L69) to deps, and add it to tddy-daemon's Cargo `[dependencies]`.
C4. The common-room slot carries the transport that opened its room. `CommonRoomSlot`
(livekit_peer_forwarder.rs:18) becomes `Arc<RwLock<Option<CommonRoomLink>>>`, with
`pub struct CommonRoomLink { pub room: Arc<Room>, pub transport: Arc<dyn LiveKitTransport> }` and `Clone`. The other
slot spellings change to `CommonRoomSlot` too: livekit_peer_discovery.rs:119, common_room_supervisor.rs:251,
discovery_loop.rs:38/:332, oauth_loopback_tunnel.rs:335, peer_registry.rs:308, livekit_peer_transport.rs.
Writers: discovery_loop.rs:76 and :379. Readers that need the room read `.room`; this includes
tddy-daemon credential_sync.rs, tasks.rs and build_context.rs:65 (where the type is written out). The constructors
`LiveKitPeerForwarder::new(slot)` (L34), `LiveKitEligibleDaemonSource::new(config, registry, room_slot)`
(peer_registry.rs:305), `LiveKitDiscoveryHandles { .. }` (L117) and `spawn_oauth_loopback_tunnel(config, room_slot)`
(oauth_loopback_tunnel.rs:333) keep their signatures. The 16 daemon-rpc and 5 session-lifecycle tests that build
these handles with `Arc::new(RwLock::new(None))` compile unchanged.
- livekit_peer_forwarder.rs:83-101: `peer_client` returns `Arc<dyn RpcClientTransport>` from
  `link.transport.rpc_client(link.room, target)`, and its call sites (L119, L137) use the trait methods.
- oauth_loopback_tunnel.rs:103: `link.transport.start_bidi_stream(room, target, room.subscribe(), "loopback_tunnel.
  LoopbackTunnelService", "StreamBytes")`. `bridge_tcp_to_tunnel` (L96) takes the `CommonRoomLink`.
C5. Inject the port at the entry points. The new parameter is `transport: Arc<dyn LiveKitTransport>`, last unless
noted:
- `SessionRoomRegistry::new(git: GitProgram, fs: Arc<dyn Fs>)` (registry.rs:225) gets `transport`, stored in a new
  field. `join_room<S: RpcService>(…) -> Result<JoinedParticipant<S>, Status>` (L433) becomes non-generic: it takes
  `service: Arc<dyn RpcService>` and returns `Box<dyn JoinedRoom>`. `create_room` (L404) uses
  `transport.room_metadata(..)`. The `open*`/`register` generics at opening.rs:52,93,105,193,206,286 wrap
  `Arc::new(service) as Arc<dyn RpcService>`. `activity`/`agents`/`publisher` (registry.rs:190/195, poll.rs:63-68)
  become `Arc<dyn BroadcastPublishing>` and `metadata: Arc<dyn RoomMetadataWriter>`. `activity_publisher` and
  `agents_publisher` (L264/L276) return `Option<Arc<dyn BroadcastPublishing>>`. `impl OutboxPublisher for
  BroadcastPublisher` (agent_room_ports.rs:16) becomes `pub(crate) struct BroadcastOutbox(pub Arc<dyn
  BroadcastPublishing>)` with the same body.
- `LiveKitTerminalExposure::from_config(config: &DaemonConfig) -> Option<Arc<Self>>` (terminal_exposure.rs:38) gets
  `transport`. L73 uses `transport.connect(..)`, L86-87 `participant.room()` and `metadata_publish_lock()`, L117
  `transport.spawn_local_participant_metadata_watcher(..)` (the transport is passed into
  `spawn_session_metadata_republisher`, L108).
- `CommonRoomParts` (common_room_connector.rs:20) gets `pub transport: Arc<dyn LiveKitTransport>`. Pass it on in
  `DaemonCommonRoomConnector::new` (common_room_supervisor.rs:288) to `serve_rpc_participant_until_shutdown`
  (rejoin.rs:83, which uses `transport.join(..)` at L110) and to the discovery spawn at common_room_supervisor.rs:329.
- `spawn_common_room_discovery_loop(config, registry, room_slot, signing_key, status, codebase_connections, metrics)`
  (discovery_loop.rs:35) gets `transport`, passed to `connect_common_room_publish_metadata` (metadata_publish.rs:70,
  where L83 becomes `transport.pin_webrtc_runtime()`). It writes `CommonRoomLink { room, transport }` into the slot.
- `room_roster_from_config(livekit: Option<&LiveKitConfig>) -> Arc<dyn RoomRoster>` (livekit_rooms_stream.rs:74)
  gets `transport`. `configured_roster` (L85) uses `transport.room_roster(..)`. `impl RoomRoster for
  LiveKitRoomRoster` (L39) becomes `impl RoomRoster for TransportRoomRoster(Arc<dyn RoomRosterReader>)`, which keeps
  `.map_err(RosterError::ReadFailed)`.
C6. Callers, with what they pass:
- tddy-daemon passes `Arc::new(tddy_livekit::SdkLiveKitTransport)`, built once in `runtime/build_context.rs`
  (beside `open_rooms`, L104) and handed down. Sites: integrations.rs:79,85,157 · build_context.rs:224 (parts) ·
  tasks.rs:128 · mount.rs:393 · livekit_host_ports.rs:34 · tests common_room_key_trust_acceptance.rs:198,
  session_agent_remote_acceptance.rs:353/501, session_room_cross_host_acceptance.rs:352,
  remote_managed_worktree_cross_host_acceptance.rs:320, split_session_resume_acceptance.rs:263,
  daemon_rpc_participant/mod.rs:53. Tests that put a room into a slot wrap it in `CommonRoomLink`.
- tddy-session-lifecycle tests session_room_acceptance.rs:394/478/1470 (a real LiveKit testkit). Row T33 already
  lets them name `tddy_livekit`, so they pass `SdkLiveKitTransport`. No new edge.
- tddy-session-lifecycle/whole/tools-cli-tests session_sync_livekit_acceptance.rs:250 (wiring_tests_only) passes
  `SdkLiveKitTransport`.
- daemon-livekit's own tests (agent_room_ports.rs:150, session_delta_stores.rs:120, livekit_rooms_stream.rs:661,
  tests/split_rooms.rs:41, tests/session_rooms_port.rs:15, tests/session_room_wiring_acceptance.rs:35) connect to no
  server. They get a fake, `tests/support/no_livekit.rs` plus a `#[cfg(test)]` copy in src, whose every method fails
  with `"no LiveKit server in this test"`. If an assertion depends on what the real transport does, the test moves to
  a new `packages/tddy-daemon-livekit/whole/wiring-tests` (wiring_tests_only, built like
  `tddy-host-roster/whole/wiring-tests`) and uses `SdkLiveKitTransport`. Decide this per test and record it.
- `livekit_rooms_stream.rs:661` (`room_roster_from_config(livekit).list_rooms()` on an unconfigured block) still
  returns `UnconfiguredRoomRoster` before it reaches the transport.
C7. `tddy-screenshare` (P240). `run_bridge<C>(config: BridgeConfig) -> Result<()>` (bridge.rs:178) gets
`transport: Arc<dyn LiveKitTransport>`, threaded through `start_bridge` (bridge.rs:280) and
`publish_to_livekit` (L311). L320 becomes `transport.connect(&config.livekit_url, &config.livekit_token,
Arc::new(input_svc), tddy_room_options(ContinualGatheringPolicy::GatherOnce))`, and L334/L344 use `room()` and `run()`.
streamer.rs:73 → `tddy_livekit_api::api::tddy_room_options`. In BUILD.bazel and Cargo.toml, replace `tddy-livekit`
with `/api`. The callers `tddy-rdp/whole/src/main.rs:19`, `tddy-vnc/whole/src/main.rs:20` and
`tddy-ios-emulator/whole/src/main.rs:25` pass `Arc::new(tddy_livekit::SdkLiveKitTransport)`, and their whole
BUILD and Cargo add `tddy-livekit`.

### D. `room_token_minter` to `tddy-daemon-livekit/api` (T5, T53)
D1. Move `room_tokens.rs` (`pub fn room_token_minter(livekit: Option<&LiveKitConfig>) -> Arc<dyn
RoomTokenMinter>`, L13, plus `ConfiguredMinter` and `IncompleteBlock`) into `packages/tddy-daemon-livekit/api/`
as `room_tokens.rs`, a `pub mod room_tokens` of `mod.rs`. It uses only `TokenGenerator` (A2),
`tddy_daemon_extensions::{NoRoomTokens, RoomTokenMinter}` (re-exported at tddy-daemon-extensions/src/lib.rs:42),
`tddy_daemon_kernel_config::LiveKitConfig` (L537) and `tddy_rpc::Status` (lib.rs:22). The api BUILD adds deps
`//packages/tddy-daemon-kernel/config:tddy-daemon-kernel-config` and `//packages/tddy-livekit/api`. In src/lib.rs,
`pub mod room_tokens` becomes `pub use tddy_daemon_livekit_api::api::room_tokens;`, so the path
`tddy_daemon_livekit::room_tokens::room_token_minter` stays.
D2. T5: tddy-daemon-auth auth.rs:879,1090,1226,1253,1273 · session_identity.rs:151 ·
tests/cross_crate_session_token_acceptance.rs:165 · tests/token_service_acceptance.rs:153,162 →
`tddy_daemon_livekit_api::api::room_tokens::room_token_minter`. In BUILD.bazel:17 the dev_dep →
`//packages/tddy-daemon-livekit/api`. Remove the entry at Cargo.toml:47. The doc comment at signing_key.rs:329 names
`tddy_daemon_livekit_api::api::AdvertisedSigningKey`.
D3. T53 and T54: move `tests/remote_git_livekit_acceptance.rs`, `tests/real_git_interop.rs` and
`tests/remote_git_livekit_support/` into a new `packages/tddy-worktree-service/whole/wiring-tests`
(wiring_tests_only). Register it in the root Cargo `members`, the root BUILD package list, and crates.json. Bring
along its `nonhermetic_tests` "livekit" tags, `test_bins`/`stage_test_bins`, and the dev_deps those suites use. They
keep `LiveKitParticipant::connect(…, RoomOptions::default(), …)` (support/mod.rs:311). tests/remote_git_relay_acceptance.rs:515
→ `tddy_livekit_api::api::MAX_CHUNK_FRAME_BYTES`. Doc comments at remote_git_service.rs:79 and
stream_read_worktree_file_rpc_acceptance.rs:9 are updated. In tddy-worktree-service, drop the dev_deps
`tddy-daemon-livekit` and `tddy-livekit`, add `//packages/tddy-livekit/api`, and keep `tddy-livekit-testkit` only if a
remaining test uses it.

### E. Session catalog (P53)
E1. Create `packages/tddy-session-catalog/api` (`tddy_rust_api(crate_name = "tddy_session_catalog", crates = ["serde"],
proc_macro_crates = ["async-trait"], deps = ["//packages/tddy-fs/contract:tddy-fs-contract","//packages/tddy-task/api"])`).
Move into it `CatalogCapabilities` (entry.rs:49) and `BuildTargetCatalogEntry` (entry.rs:61), both plain data with
serde derives; `BuildTargetSummary` (store.rs:83); and `pub trait BuildCatalogProvider { fn discover(&self, repo_root:
&Path) -> Result<Vec<BuildTargetCatalogEntry>, String>; }` (provider.rs). The old modules re-export them.
E2. New port in the same api:
`#[async_trait] pub trait SessionCatalogs: Send+Sync { async fn open_and_populate(&self, fs: Arc<dyn Fs>, session_dir:
&Path, repo_root: Option<&Path>, tddy_data_dir: &Path, tasks: &dyn Tasks, session_id: &str) -> Result<Arc<dyn
BuildTargetListing>, String>; }`. It replaces `SessionCatalog::open_and_populate_on(fs, session_dir, repo_root,
tddy_data_dir, tasks: &dyn Tasks, session_id, build_provider: Option<Arc<dyn BuildCatalogProvider>>) ->
Result<Arc<SessionCatalog>, CatalogError>` (read.rs:61), called with `build_catalog_provider()` (provider.rs).
`#[async_trait] pub trait BuildTargetListing: Send+Sync { async fn list_build_targets(&self) ->
Result<Vec<BuildTargetSummary>, String>; }` replaces `list_build_targets(&self, query: &DiscoveryQuery)` with
`&Default::default()` (read.rs:132). The `String` is `CatalogError::to_string()`, so `Status::internal` keeps its
text. `Tasks` is `tddy_task_api::api::Tasks` (tddy-task/api/mod.rs:15-17). The impl is
`tddy_session_catalog::SqliteSessionCatalogs` (src/read.rs), re-exported in lib.rs.
E3. `tddy-bsp`. `BspServiceImpl::new(fs, engine, session_dir, repo_root, tddy_data_dir, tasks)` (service.rs:70) and
`DaemonBspService::new(fs, engine, resolver, tddy_data_dir, tasks)` (bsp_service.rs:46) each get `catalogs: Arc<dyn
SessionCatalogs>`, last, and so does `build_bsp_service_entry(..)` (lib.rs:37). Thread it at bsp_service.rs:65 and
lib.rs:44. service.rs:66/95-138 hold `Arc<dyn BuildTargetListing>`. provider.rs:12 and service.rs:22,354 import from
`tddy_session_catalog_api::api`. Delete `register_catalog_provider` (provider.rs:114) and its re-export at lib.rs:25.
In BUILD and Cargo, `tddy-session-catalog` → `//packages/tddy-session-catalog/api`.
E4. Callers: tddy-daemon mount_entries.rs:276 passes `Arc::new(tddy_session_catalog::SqliteSessionCatalogs)`, and
mount_host.rs:520 calls `tddy_session_catalog::register_build_catalog_provider(tddy_bsp::build_catalog_provider(engine))`
(add `//packages/tddy-session-catalog` to tddy-daemon's deps). tddy-coder run.rs:1650/3072 make the same register
call, and run.rs:2046 passes `SqliteSessionCatalogs`. That uses the existing P81 edge, so no new row. The bsp/whole
tests bsp_service_acceptance.rs:66/76, session_catalog_populate.rs:27 and daemon_bsp_service_acceptance.rs:39/51
are wiring_tests_only and pass the same. lib.rs `unbundle_service_entry_tests` gets an inline fake `SessionCatalogs`
that the test never calls.

### F. Telegram (P360)
F1. Move `active_elicitation.rs`, `telegram_tracked_session.rs`, `elicitation.rs` and `telegram_github_link.rs`,
with their tests, from `packages/tddy-telegram/src` to `packages/tddy-telegram-control/src`, verbatim apart from
paths. None of them refers to `crate::sender` or `crate::status`. Add these to telegram-control's BUILD and Cargo:
base64 0.22, hmac 0.12, sha2 0.10 and subtle 2.6, the versions tddy-telegram already has, so no crate is new to the
workspace; also `//packages/tddy-daemon-kernel/config:tddy-daemon-kernel-config`, `//packages/tddy-github/api:api`,
and the dev_dep `//packages/tddy-github/session-token:tddy-github-session-token` (a library). Drop the ones
tddy-telegram no longer uses.
F2. Move `InMemoryTelegramSender` and `type RecordedMessage` (sender.rs:126-~200) into `tddy_telegram_api::api`
(mod.rs, beside `RecordedHtmlMessage` at L37). sender.rs keeps `pub use crate::api::InMemoryTelegramSender;`.
F3. In telegram_bot.rs:30, `type Harness = Arc<Mutex<TelegramSessionControlHarness<TeloxideSender>>>` becomes
`type Harness<S> = Arc<Mutex<TelegramSessionControlHarness<S>>>`, generic over `S: TelegramSender + Send + Sync +
'static`, at L60, 135, 176, 190 (`run_telegram_bot`), 212 and 384. Drop L12. tddy-daemon tasks.rs:193 infers `S`.
F4. In telegram_notifier.rs:31-34, the re-export becomes `pub use tddy_telegram_api::api::{InMemoryTelegramSender,
InlineKeyboardRows, TelegramSender};`. `TelegramSender` and `InlineKeyboardRows` are at api/mod.rs:15 and :12.
`send_daemon_lifecycle_message`, `send_telegram_via_teloxide`, `send_telegram_with_inline_keyboard` and
`TeloxideSender` are re-exported by tddy-telegram's lib.rs:50. Their tddy-daemon callers switch to `tddy_telegram::…`:
server.rs:16, tasks.rs:180, telegram_wiring.rs:42/103. The coordinator paths move to `tddy_telegram_control::…`:
telegram_wiring.rs:116/119. telegram_session_subscriber.rs:331 →
`tddy_telegram_api::api::TELEGRAM_INTEGRATION_ID` (mod.rs:9). The telegram-control src and tests that import
`tddy_telegram::{active_elicitation,telegram_tracked_session,elicitation,telegram_github_link}` switch to `crate::`
or `tddy_telegram_control::`. Its tests reach `RecordedHtmlMessage` at `tddy_telegram_api::api::RecordedHtmlMessage`.
F5. telegram-control BUILD and Cargo: `//packages/tddy-telegram` → `//packages/tddy-telegram/api`.

## Verification

`scripts/bazel-run.sh test --disk_cache= //tools/flat-dependencies:all` passes. Each changed package passes
`build --keep_going -Dwarnings`, together with the 1-hop rdeps of tddy-livekit, tddy-daemon-livekit,
tddy-session-catalog, tddy-bsp, tddy-telegram, tddy-telegram-control and tddy-screenshare. The hermetic structure
tests of the touched packages pass. `bash scripts/run-ci-script-checks.sh` passes, and so does
`rustfmt --edition 2021 --check` on the changed files. CI is the gate.

## Decisions

- **The transport rides in the common-room slot** (C4) instead of being a parameter of `LiveKitPeerForwarder::new`
  and `LiveKitEligibleDaemonSource::new`. Rejected alternative: a field on `LiveKitDiscoveryHandles`. That would edit
  21 daemon-rpc and session-lifecycle tests, and daemon-rpc has no edge to `tddy-livekit` it could pass an
  implementation through, so the field would force fakes there. The connection's transport is the one that opened
  the room, so keeping them together is accurate.
- **`TokenGenerator` and `room_token_minter` go into apis.** Both are values from config that sign a JWT, with no
  I/O and no state. Rejected alternatives: a library part `tddy-livekit/token`, which means a new crate for one file;
  test-local minters in daemon-auth, which would duplicate `ConfiguredMinter`. The cost: `tddy-daemon-livekit/api`
  now reaches the `livekit` SDK. Its only consumers are the crate itself and the daemon-auth and worktree-service
  tests, which already linked the whole crate.
- **Telegram: move, don't port.** `tddy-telegram-control` is the only deep consumer of the coordinators, so
  "they are one target" (guide, § The rule). Rejected alternative: port traits for two coordinators with about 20
  methods, and moving 19 suites to a wiring part. `InMemoryTelegramSender` goes into the api as a recording double,
  which the api's `RecordedHtmlMessage` already describes.
- **bsp no longer registers into the catalog's global.** The wiring calls `register_build_catalog_provider`
  directly, so `tddy-bsp` names nothing in `tddy-session-catalog` apart from its api.
- Complexity 5/5. C (P117) is the largest part. The [G] agent takes A, D, E and F first, then B and C, and pushes
  after each lettered step.
