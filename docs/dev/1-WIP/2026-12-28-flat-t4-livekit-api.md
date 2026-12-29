# Flat dependencies, tranche 4 node 7 (LK1): LiveKit values, the session catalog's api, and Telegram

**Type**: Refactor
**Complexity**: 4/5

## Responsibility

This node cuts eight deep → deep edges. Afterwards each caller depends on one of: an `:api` (values and port traits),
its own test support, or a tests-only wiring part that a test moves into. A test that needs a second real module
counts as a wiring test.

- **`tddy-livekit/api`** (new) holds values only: the frame limit, the payload limit and the JWT TTL. Everything that
  does work stays in `tddy-livekit`, including `TokenGenerator`'s JWT signing. The LiveKit transport port and the token-minting port
  are node LK2, which cuts P117 and P240.
- **`tddy-session-catalog/api`** (new) holds the `BuildCatalogProvider` port, the catalog value types and a
  `SessionCatalogs` port over the SQLite catalog. The wiring passes `tddy-bsp` its catalog, and the wiring now makes
  the global registration call instead of bsp.
- **Telegram.** The stateful coordinators, the elicitation formatting and the GitHub-link store move from
  `tddy-telegram` to `tddy-telegram-control`, their only deep consumer. `tddy-telegram` keeps the teloxide transport
  and status. The test double `InMemoryTelegramSender` moves to telegram-control's test support.
- **Test-only rows.** Tests that only use a constant switch to the api value. Tests that sign a real room JWT
  (daemon-auth) or join a real LiveKit server (worktree-service) move to new `whole/wiring-tests` parts.

## Rows cut

P53 tddy-bsp→tddy-session-catalog · P360 tddy-telegram-control→tddy-telegram · T5 tddy-daemon-auth→tddy-daemon-livekit ·
T26 tddy-screen-sharing→tddy-livekit · T29 tddy-session-files→tddy-livekit · T53 tddy-worktree-service→tddy-daemon-livekit ·
T54 tddy-worktree-service→tddy-livekit · T52 tddy-worktree-service→tddy-daemon-auth (cut here, see Decisions). P117 and P240 stay in the allowlist (byte-identical) and belong to LK2.

## Boundaries

- No behaviour changes and no test is weakened: a moved test keeps its body, and error texts are unchanged.
- `room_token_minter` (`tddy-daemon-livekit/src/room_tokens.rs:13`) stays where it is. In production it is already
  injected as `Arc<dyn RoomTokenMinter>` into `build_token_service_entry` and `LiveKitTokenServiceImpl::new`; only
  tests named the implementation. `tddy-daemon-livekit/api` does not change and does not gain the livekit SDK.
- Out of scope: these crates' other rows (P69, P81, T9, T31, T33, …). Where a call site of a changed constructor
  sits in one of those crates, it is edited without adding an edge.
- Size: `tddy-telegram-control` grows from 5,997 to about 6,950 production lines, which stays under the limit.

## Dependencies

None. Before every push, the branch must contain `origin/master`'s tip; merge or rebase it in.

## Plan

Signatures are copied from master `3a74e1348`, which does not differ from `f25693e35` in these crates. `L` means
file:line. Callers name an api by its crate: `tddy_<crate>_api::api::…`.

### A. LiveKit values (T26, T29, part of T54)
A1. Create `packages/tddy-livekit/api/{BUILD.bazel,lib.rs,mod.rs}`, built like `packages/tddy-screenshare/api`:
`tddy_rust_api(crate_name = "tddy_livekit")`, with no crates and no deps. Set `has_api = True` in
`packages/tddy-livekit/BUILD.bazel`, and add `pub use tddy_livekit_api::api;` to `src/lib.rs`.
A2. `mod.rs` holds exactly three values. Each old site keeps `pub use crate::api::…`, so paths such as
`tddy_livekit::chunking::MAX_CHUNK_FRAME_BYTES` still resolve.
- `pub const MAX_CHUNK_FRAME_BYTES: usize = 60_000;` (chunking.rs:31)
- `pub const MAX_BROADCAST_PAYLOAD_BYTES: usize = 8 * 1024;` (broadcast.rs:22)
- `pub const DEFAULT_LIVEKIT_JWT_TTL_SECS: u64 = 6 * 60 * 60;` replaces token.rs:15
  `= livekit_api::access_token::DEFAULT_TTL.as_secs()`. livekit-api 0.5.2 defines `DEFAULT_TTL` as 3600 * 6 at
  access_token.rs:29. A new unit test in `token.rs` pins
  `DEFAULT_LIVEKIT_JWT_TTL_SECS == livekit_api::access_token::DEFAULT_TTL.as_secs()`, so the api needs no crate.
A3. T26: at `tddy-screen-sharing/src/screen_sharing_service_tests.rs:1398`, use
`tddy_livekit_api::api::DEFAULT_LIVEKIT_JWT_TTL_SECS`. At `BUILD.bazel:19`, change the dev_dep
`//packages/tddy-livekit` to `//packages/tddy-livekit/api`. Remove `tddy-livekit` from Cargo.toml:56: an `:api` has
no manifest of its own.
A4. T29: at `tddy-session-files/tests/context_file_frames_unit.rs:15`, use
`use tddy_livekit_api::api::MAX_CHUNK_FRAME_BYTES;`. Change the dev_dep at BUILD.bazel:22 to `/api`, remove
Cargo.toml:67, and fix the doc comment path at `src/context_files.rs:68`.

### D. Real-module tests move to wiring parts (T5, T53, T54)
D1. **T53/T54.** Create `packages/tddy-worktree-service/whole/wiring-tests`. Its class is `wiring_tests_only`, and it
is built like `packages/tddy-host-roster/whole/wiring-tests`: `testonly`, `lib = False`, and `test_compile_data` on
the parent's cargo files. Register it in the root `Cargo.toml` members, in the root `BUILD.bazel` cargo-files and
package lists (as `tddy-host-roster/whole/wiring-tests` is, at BUILD.bazel:262/:339), and in `crates.json`.
- Move these unchanged: `tests/remote_git_livekit_acceptance.rs`, `tests/real_git_interop.rs` and
  `tests/remote_git_livekit_support/`. The support module keeps `LiveKitParticipant::connect(…, RoomOptions::default(),
  …)` (support/mod.rs:311) and `room_token_minter(..)` (:265).
- Bring along their "livekit" `nonhermetic_tests` entries, `test_bins` and `stage_test_bins`.
- Bring along the dev_deps they use: tddy-daemon-auth, tddy-daemon-livekit, tddy-livekit, tddy-livekit-testkit,
  tddy-projects, tddy-github-session-token, tddy-worktree-service, plus whatever else their imports name.
- At `tests/remote_git_relay_acceptance.rs:515`, use `tddy_livekit_api::api::MAX_CHUNK_FRAME_BYTES`. Fix the doc
  comment paths at `src/remote_git_service.rs:79` and `tests/stream_read_worktree_file_rpc_acceptance.rs:9`.
- In tddy-worktree-service, drop the dev_deps `tddy-daemon-livekit` and `tddy-livekit` and add
  `//packages/tddy-livekit/api`. Keep `tddy-livekit-testkit` only if a test that stays still uses it.
D2. **T5.** Every daemon-auth test that calls `tddy_daemon_livekit::room_tokens::room_token_minter` needs the real
minter: `tests/token_service_acceptance.rs:12` verifies the minted JWT with `livekit_api::access_token::TokenVerifier`.
So these tests move unchanged to a new `packages/tddy-daemon-auth/whole/wiring-tests` (`wiring_tests_only`,
registered as in D1).
- Move both suites whole: `tests/token_service_acceptance.rs` and `tests/cross_crate_session_token_acceptance.rs`.
- From `src/auth.rs`, move the inline tests under `mod tests` (L581) that go through `a_mint` (L871),
  `a_registered_mint` (L1083) or `room_token_minter` (L1226, L1253, L1273), together with the helpers they use. Find
  them with `grep -n "a_mint(\|a_registered_mint(\|room_token_minter" src/auth.rs`. They go to a new
  `tests/token_mint_acceptance.rs`.
- The moved tests reach daemon-auth only through public paths:
  `tddy_daemon_auth::auth::{build_auth_entries (auth.rs:137), build_token_service_entry (:283),
  LiveKitTokenServiceImpl (:415, ::new :422)}` (`pub mod auth;`, lib.rs:33) and
  `tddy_daemon_auth::session_identity::build_session_identity` (session_identity.rs:54; `pub mod session_identity;`,
  lib.rs:40). If a moved test needs an item that is not public, stop and report it; do not widen visibility.
- `src/session_identity.rs:151`: replace `room_token_minter(None)` with
  `Arc::new(tddy_daemon_extensions::NoRoomTokens)`. It is the same value: room_tokens.rs:14-16 returns `NoRoomTokens`
  for `None`, and it is re-exported at tddy-daemon-extensions/src/lib.rs:42.
- The doc comment at `src/signing_key.rs:329` names `tddy_daemon_livekit_api::api::AdvertisedSigningKey`.
- Drop the dev_dep `//packages/tddy-daemon-livekit` (BUILD.bazel:17) and Cargo.toml:47.

### E. Session catalog (P53)
E1. Create `packages/tddy-session-catalog/api`: `tddy_rust_api(crate_name = "tddy_session_catalog", crates =
["serde"], proc_macro_crates = ["async-trait"], deps = ["//packages/tddy-fs/contract:tddy-fs-contract",
"//packages/tddy-task/api"])`. Move these into it, and have the old modules re-export them:
- `CatalogCapabilities` (entry.rs:49) and `BuildTargetCatalogEntry` (entry.rs:61), both primitive data with serde
  derives.
- `BuildTargetSummary` (store.rs:83).
- `pub trait BuildCatalogProvider: Send + Sync { fn discover(&self, repo_root: &Path) ->
  Result<Vec<BuildTargetCatalogEntry>, String>; }` (provider.rs).

`register_build_catalog_provider` and `build_catalog_provider` stay in the implementation: they hold global state.
E2. Add two ports to the api.
- `#[async_trait] pub trait SessionCatalogs: Send + Sync { async fn open_and_populate(&self, fs: Arc<dyn
  tddy_fs_contract::Fs>, session_dir: &Path, repo_root: Option<&Path>, tddy_data_dir: &Path, tasks: &dyn
  tddy_task_api::api::Tasks, session_id: &str) -> Result<Arc<dyn BuildTargetListing>, String>; }`
  - It replaces `SessionCatalog::open_and_populate_on(fs, session_dir, repo_root, tddy_data_dir, tasks: &dyn Tasks,
    session_id, build_provider: Option<Arc<dyn BuildCatalogProvider>>) -> Result<Arc<SessionCatalog>,
    CatalogError>` (read.rs:61), called with `build_catalog_provider()`.
  - `Tasks` is reachable through `pub use tddy_task_contract::{…, Tasks, TasksFactory}` at tddy-task/api/mod.rs:15-17.
- `#[async_trait] pub trait BuildTargetListing: Send + Sync { async fn list_build_targets(&self) ->
  Result<Vec<BuildTargetSummary>, String>; }`
  - It replaces `list_build_targets(&self, query: &DiscoveryQuery) -> Result<Vec<BuildTargetSummary>, CatalogError>`
    (read.rs:132), which is always called with `&Default::default()`.
  - The `String` is `CatalogError::to_string()`, so the text bsp puts in `Status::internal(..)` is unchanged.
- The implementation is `pub struct SqliteSessionCatalogs;` in `src/read.rs`, re-exported in lib.rs beside L27.
E3. In `tddy-bsp`, add `catalogs: Arc<dyn SessionCatalogs>` as the last parameter of:
- `BspServiceImpl::new(fs, engine, session_dir, repo_root, tddy_data_dir, tasks)` (service.rs:70)
- `DaemonBspService::new(fs, engine, resolver, tddy_data_dir, tasks)` (bsp_service.rs:46)
- `build_bsp_service_entry(fs, engine, session_paths, tddy_data_dir, tasks)` (lib.rs:37)

Then:
- Thread it through at bsp_service.rs:65 and lib.rs:44.
- The cache at service.rs:66 becomes `Mutex<Option<Arc<dyn BuildTargetListing>>>`, and service.rs:95-138 call the
  ports.
- provider.rs:12 and service.rs:22/354 import from `tddy_session_catalog_api::api`.
- Delete `register_catalog_provider` (provider.rs:114) and its re-export at lib.rs:25. Keep `build_catalog_provider`
  (provider.rs:107).
- In BUILD and Cargo, replace `tddy-session-catalog` with `//packages/tddy-session-catalog/api`.
- The lib.rs `unbundle_service_entry_tests` get an inline `SessionCatalogs` fake that they never call; they check
  only the entry name.
E4. Callers.
- tddy-daemon: `mount_entries.rs:276` passes `Arc::new(tddy_session_catalog::SqliteSessionCatalogs)`.
  `mount_host.rs:520` calls
  `tddy_session_catalog::register_build_catalog_provider(tddy_bsp::build_catalog_provider(engine))`. Add
  `//packages/tddy-session-catalog` to tddy-daemon's deps.
- tddy-coder: `run.rs:1650/3072` make the same register call, and `run.rs:2046` passes `SqliteSessionCatalogs`. This
  goes through the existing P81 edge, so no row is added.
- The bsp whole tests (`wiring_tests_only`) pass the same: `bsp_service_acceptance.rs:66/76`,
  `session_catalog_populate.rs:27`, `daemon_bsp_service_acceptance.rs:39/51`.

### F. Telegram (P360)
F1. Move `active_elicitation.rs`, `telegram_tracked_session.rs`, `elicitation.rs` and `telegram_github_link.rs`, with
their `#[cfg(test)]` modules, from `packages/tddy-telegram/src` to `packages/tddy-telegram-control/src`. Change only
paths. None of them uses `crate::sender` or `crate::status`. Add to telegram-control's BUILD and Cargo:
- base64 0.22, hmac 0.12, sha2 0.10 and subtle 2.6: the versions tddy-telegram's Cargo.toml already pins, so no
  crate is new to the workspace.
- `//packages/tddy-daemon-kernel/config:tddy-daemon-kernel-config` (a library).
- `//packages/tddy-github/api:api`.
- dev: `//packages/tddy-github/session-token:tddy-github-session-token` (a library).

Drop from tddy-telegram the deps it no longer uses.
F2. **InMemoryTelegramSender moves to telegram-control's test support.** telegram-control's tests are its only users,
apart from one tddy-telegram suite, which gets a local recorder.
- Move `type RecordedMessage` and `InMemoryTelegramSender`, with its `Default`, its inherent impl and its
  `impl TelegramSender` (sender.rs:125 to the end of that impl), into
  `packages/tddy-telegram-control/tests/support/in_memory_sender.rs`. Move `collect_outbound_messages`
  (telegram_session_control/mod.rs:447-466) there too; only tests call it.
- Each suite that uses them adds `mod support;`, following the precedent of
  `tddy-worktree-service/tests/remote_git_livekit_support/mod.rs`.
- The inline tests of `telegram_notifier.rs` (L1341-1739) include the same file:
  `#[cfg(test)] #[path = "../tests/support/in_memory_sender.rs"] mod in_memory_sender;`, with the file added to the
  unit test's compile data. If the macro cannot do that, move those inline tests unchanged into `tests/`.
- Remove `InMemoryTelegramSender` from `tddy-telegram` (sender.rs, and the re-export at lib.rs:50).
- `tddy-telegram/tests/telegram_integration_status_acceptance.rs:18/184` defines a local recording `TelegramSender`,
  like `ARecordingSender` in tddy-telegram's lib.rs tests.
F3. At `telegram_bot.rs:30`, change `type Harness = Arc<Mutex<TelegramSessionControlHarness<TeloxideSender>>>` to
`type Harness<S> = Arc<Mutex<TelegramSessionControlHarness<S>>>`. Make the functions at L60, 135, 176, 190
(`run_telegram_bot`), 212 and 384 generic over `S: TelegramSender + Send + Sync + 'static`. Drop L12. At
`tddy-daemon/src/runtime/tasks.rs:193`, `S` is inferred.
F4. Change the re-export at `telegram_notifier.rs:31-34` to
`pub use tddy_telegram_api::api::{InlineKeyboardRows, TelegramSender};`. `TelegramSender` is at api/mod.rs:15 and
`InlineKeyboardRows` at :12. Then update these call sites:
- tddy-daemon `server.rs:16`, `tasks.rs:180`, `telegram_wiring.rs:42/103`: use
  `tddy_telegram::{send_daemon_lifecycle_message, TeloxideSender}` (re-exported at tddy-telegram lib.rs:50).
- tddy-daemon `telegram_wiring.rs:116/119`: use `tddy_telegram_control::{active_elicitation,
  telegram_tracked_session}`.
- `telegram_session_subscriber.rs:331`: use `tddy_telegram_api::api::TELEGRAM_INTEGRATION_ID` (mod.rs:9).
- telegram-control's imports from `tddy_telegram::{active_elicitation, telegram_tracked_session, elicitation,
  telegram_github_link}` become `crate::`, or `tddy_telegram_control::` in its tests.
- Its tests use `tddy_telegram_api::api::RecordedHtmlMessage` (mod.rs:37).
F5. In telegram-control's BUILD and Cargo, replace `//packages/tddy-telegram` with `//packages/tddy-telegram/api`.

## Verification

- `scripts/bazel-run.sh test --disk_cache= //tools/flat-dependencies:all` passes.
- Each changed package passes `build --keep_going -Dwarnings`, together with the 1-hop rdeps of tddy-livekit,
  tddy-session-catalog, tddy-bsp, tddy-telegram and tddy-telegram-control.
- The hermetic structure tests of the touched packages pass.
- `bash scripts/run-ci-script-checks.sh` passes.
- `rustfmt --edition 2021 --check` passes on the changed files.
- CI is the gate.

## Decisions

- **P117 and P240 move to node LK2** (orchestrator). Both need the `LiveKitTransport` port, since P240's bridge
  connects through it, so both rows were restored byte-identical. LOCKED_ROWS was never edited.
- **The api holds values only** (orchestrator). `TokenGenerator` signs JWTs and `room_token_minter` mints tokens,
  which is behaviour. LK2 adds a token-minting port. Here, the daemon-auth tests that need the real minter become
  wiring tests.
- **InMemoryTelegramSender goes into telegram-control's test support** (orchestrator: a test double never goes in an
  api). A `library_for_tests` part cannot hold it, because that class may depend only on libraries and contracts,
  and `TelegramSender` lives in an interface.
- **Telegram moves rather than gets ports.** `tddy-telegram-control` is the coordinators' only deep consumer, so
  "they are one target" (guide, § The rule). The alternative was ports for two coordinators with about 20 methods,
  plus 19 suites moved to a wiring part.
- **bsp no longer registers into the catalog's global.** The wiring makes the call, so `tddy-bsp` names nothing of
  `tddy-session-catalog` except its api.
- **T52 cut here:** the worktree-service→daemon-auth edge went away with T53/T54's cut; moved from node ID2, which keeps
  P39 (orchestrator).
- **The git-marker guard scans the `whole/` parts too.** `real_git_interop.rs` moved under `whole/wiring-tests`, which
  `host_git_marker_guard.rs` did not read.
- **The sender double is two support files**, `in_memory_sender.rs` (also compiled into the unit tests) and
  `outbound_messages.rs` (integration suites only), each suite declaring what it uses.
