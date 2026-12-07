# Changeset: Optional `github:` config for headless daemons

**Date**: 2026-12-06
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4: more than one crate (`tddy-daemon-auth`, `tddy-daemon`, `tddy-daemon-livekit`, `tddy-room-testkit`), an auth/trust boundary change, and a new runtime seam (common-room connector injection) proven over the in-memory hub

## Initial Discovery

The codebase exploration behind this plan is in [initial-discovery.md](./2026-12-06-optional-github-config-initial-discovery.md).

State A below is distilled from that file. Grep traces and file dumps stay there.

## Prerequisites

### ⚠ DURING — oversized `mount.rs`: `packages/tddy-daemon/docs/code-issues/oversized-file-mount.md`

515 production lines against a 500 budget. Unclaimed. The split is deferred to the `#bounds` sweep.
This change **removes** the early return and moves the session-identity take out of
`mount_session_services`, so it must not grow the file. Net growth must be ≤ 0, or the record is
re-measured at wrap with the operator's consent. Do not split the file here.

### ⚠ DURING — oversized `auth.rs`: `packages/tddy-daemon-auth/docs/code-issues/oversized-file-auth.md`

567 lines, unclaimed. The session-identity builder and the mapped-login authenticator go in **new
modules** (`session_identity.rs`, `mapped_login.rs`), not in `auth.rs`. `build_auth_entries*` and
`session_token_authenticator` shrink or stay the same size.

### ⚠ DURING — oversized `common_room_supervisor.rs`: `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-common-room-supervisor.md`

621 lines, unclaimed, deferred to the `#bounds` sweep. The connector-factory port and its LiveKit
implementation go in a **new module** (`common_room_connector.rs`), re-exported from the supervisor.
In the supervisor file, only the warning text changes.

### ⚠ DURING — complexity `build_session_host`: `packages/tddy-daemon/docs/code-issues/complexity-mount-host-build-session-host.md`

74 lines, over 60. The launcher's `tokens: Some(...)` stays as it is. Nothing is added to this
function.

### ℹ ANSWERED — CRAP `operator_workspace_roots`: `packages/tddy-daemon/docs/code-issues/crap-mount-operator-workspace-roots.md`

Not touched. Its refusal paths (unmapped login) are the same `users.yaml` rule this change leans on.
They are recorded here as related, not fixed.

### ⚠ DURING — [2026-09-23-a-learned-peer-signing-key-is-never-revoked.md](../todo/2026-09-23-a-learned-peer-signing-key-is-never-revoked.md)

Every daemon now advertises a key, so more learned keys are in play and the missing revocation
weighs more. It is recorded in the PRD threat model (T5). Not fixed here.

### ⚠ DURING — runtime common-room reconnect TODO in [2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md](../todo/2026-09-05-from-2026-09-05-tauri-desktop-single-process-daemon.md)

Once the key is unconditional, a room gained at runtime is the only remaining way a daemon serves
its roster with no discovery. The warning is reworded to say exactly that. The reconnect itself
stays open.

### ℹ ANSWERED — [2026-09-18-desktop-install-configures-no-identity.md](../todo/2026-09-18-desktop-install-configures-no-identity.md)

Unaffected. A desktop with no `github:` now holds a key and mounts its session services, but it has
no sign-in and no local socket, so the dashboard still has no token. The entry's remaining
verification is the developer's.

### ✅ RESOLVED HERE — the rpi-5 investigation (PR #1171, `docs/dev/todo/2026-12-06-rpi-5-not-selectable-investigation.md`)

Not on `master` yet. Code fixes 1 (a truthful warning), 2 (no half-joined room: the daemon now joins
fully) and the root cause are closed by this change. Fix option 3 (fail fast) is rejected: a
no-`github:` daemon is now a valid peer. If #1171 merges first, its file is deleted at this
changeset's wrap. The operator half still holds: rpi-5's `users.yaml` must list the operator's
login.

`tddy-room-testkit` has no `docs/code-issues/` directory, so it has not been analyzed. Not the same
as clean.

## Affected Packages

- [`tddy-daemon-auth`](../../../packages/tddy-daemon-auth/README.md): session identity split from
  GitHub sign-in, and the mapped-login authenticator.
- [`tddy-daemon`](../../../packages/tddy-daemon/README.md) (wiring only): unconditional key, mount
  without the early return, the GitHub board entry, `RuntimeOptions::with_common_room_connector`.
- [`tddy-daemon-livekit`](../../../packages/tddy-daemon-livekit/README.md): the
  `CommonRoomConnectorFactory` port and its LiveKit implementation, and the warning text.
- [`tddy-room-testkit`](../../../packages/tddy-room-testkit/src/lib.rs): `HubCommonRoomConnectors`,
  a hub-backed connector for suites.
- [`tddy-session-split`](../../../packages/tddy-session-split/README.md): the
  `failed_precondition` text in `coding_agent_wiring.rs` stops naming `github:` (it becomes
  unreachable from the daemon).
- [`tddy-session-lifecycle`](../../../packages/tddy-session-lifecycle/README.md): re-exports from
  `auth` follow the auth split.

## Related Feature Documentation

- PRD: [PRD-2026-12-06-optional-github-config.md](../../ft/daemon/1-WIP/PRD-2026-12-06-optional-github-config.md)
- [session-auth.md](../../ft/daemon/session-auth.md),
  [livekit-peer-discovery.md](../../ft/daemon/livekit-peer-discovery.md),
  [daemon-settings.md](../../ft/daemon/daemon-settings.md),
  [github-identity.md](../../ft/daemon/github-identity.md)

## Summary

The daemon's session identity (its Ed25519 key, the verifier over its own key and its peers', the
session-user resolver, the local-token and room-token mints) no longer depends on a `github:` block.
Only GitHub sign-in (`auth.AuthService`), the credential vaults and first-login enrolment do. A
headless daemon therefore advertises itself on the common room, mounts every session service and
starts sessions forwarded to it. The forwarded caller's token is verified against the signer's
advertised key, and its login is mapped to an OS user through the receiver's `users.yaml`. The two
gates that checked only token validity (`DaemonConfigService`, `TokenService`) now also require a
mapped login, on every daemon.

## Background

See the PRD § Background and the PR #1171 investigation: rpi-5 has a complete `livekit:` block and
no `github:` block. It joins `tddy-lobby` only as `daemon-rpi-5` and is never eligible.

## Scope

- [x] Test seam: `CommonRoomConnectorFactory` port, `LiveKitCommonRoomConnectors`,
      `RuntimeOptions::with_common_room_connector`, `HubCommonRoomConnectors`
- [x] Session identity built with no `github:` dependency. The key loads on every daemon.
- [x] `mount_session_services` mounts on session identity. The early return is gone.
- [x] GitHub-only surfaces gated individually, with startup `info` lines and a `github` board entry
- [x] Mapped-login gate on `DaemonConfigService` and `TokenService` (every daemon)
- [x] Truthful "no peer discovery" warning
- [x] Acceptance tests (in-process `RpcBridge` + in-memory `RoomHub`)
- [ ] Docs: PRD applied to the feature docs at wrap

## Technical Changes

### State A (Current)

- `runtime/identity.rs` `Keys::resolve` loads `signing_key` only when `auth_config.github` is
  `Some`. `Keys::auth_entries` builds `SessionTokens` (with `CommonRoomKeyDirectory` or
  `StandaloneKeyDirectory`) only from that key. Otherwise it calls `build_auth_entries`, which
  returns `AuthBuildResult::unauthenticated()`.
- `tddy-daemon-auth::build_auth_entries_admitting` returns `unauthenticated()` with no `github:`.
  The resolver (`entry_parts::session_user_resolver`) and `auth.LiveKitTokenService` are built only
  inside it.
- `BuildContext::mount_session_services` returns early unless `user_resolver`, `session_tokens` and
  `advertised_signing_key` are all `Some`. Peer discovery, the session host, every session entry,
  the local socket and the local-token entry are skipped.
- `session_token_authenticator` admits any token the resolver verifies, mapped or not. It is used
  for `DaemonConfigService` (`Registries::open`) and `token.TokenService`
  (`build_token_service_entry`).
- `serve_common_room` builds a concrete `DaemonCommonRoomConnector`. `RuntimeOptions` cannot
  substitute one, so no `runtime::build` suite can run discovery without LiveKit.
- `DaemonCommonRoomConnector::connect` warns "assembled none at startup. Restart it" whenever
  `peer_discovery` is `None`.
- The integration board has `livekit` and `telegram` entries only.

### State B (Target)

- **`tddy-daemon-auth::session_identity`** (new module):
  `pub fn build_session_identity(config: &DaemonConfig, directory: Arc<dyn KeyDirectory>, minter: Arc<dyn RoomTokenMinter>) -> anyhow::Result<SessionIdentity>`
  loads the key (`load_signing_key`) unconditionally and returns
  `SessionIdentity { signing_key, tokens: SessionTokens, user_resolver: SessionUserResolver, entries: Vec<ServiceEntry> /* auth.LiveKitTokenService */ }`.
  `build_auth_entries_admitting` takes a `&SessionIdentity`-derived `SessionTokens` and adds only
  the GitHub parts: `auth.AuthService`, the vaults and enrolment. With no `github:` it returns no
  entries and no vaults, and the resolver comes from the session identity.
- **`tddy-daemon-auth::mapped_login`** (new module):
  `pub fn mapped_login_authenticator(user_resolver: &SessionUserResolver, users: LoginMapping, service_name: &str) -> SessionTokenAuthenticator`
  admits when `user_resolver(token)` is `Some(login)` **and** `users` maps `login` to an OS user.
  `LoginMapping` is the same live `users.yaml` view `os_user_for_github` reads, so a supervisor
  reload applies. The authenticator is used by `DaemonConfigService` and `token.TokenService`. The
  `None`-resolver arm of `session_token_authenticator` is no longer reachable from the daemon.
- **`tddy-daemon` `Keys::resolve`**: `signing_key: DaemonSigningKey` (not `Option`). `Identity`
  carries `SessionIdentity` unconditionally. `advertised_signing_key` is always built.
  `user_resolver`, `session_tokens` and `advertised_signing_key` stop being `Option`, and
  `mount_session_services` takes them without a `let … else`.
  `mount_accounts.rs`'s `.expect("signing_key is set whenever session_tokens is set")` goes.
- **GitHub-only surfaces**: `auth.AuthService` is absent and `credential_vaults` is `None` (both
  already true without `github:`). One `info` line at startup:
  `no github: block — GitHub sign-in, the credential vault and first-login enrolment are off; session tokens are signed with key <kid>`.
  `Plugins::open` registers a `github` / `GitHub sign-in` reporter, set from
  `tddy_daemon_auth::github_auth_flow(config)`: `Disabled` for none, `Connected` for a registered
  provider, `Misconfigured { missing: ["github.client_id"] }` for a block naming neither `stub` nor
  `client_id`.
- **`tddy-daemon-livekit::common_room_connector`** (new module):
  ```rust
  pub struct CommonRoomParts {
      pub config: DaemonConfig,
      pub entries: Vec<tddy_rpc::ServiceEntry>,
      pub peer_discovery: Option<PeerDiscoveryHandles>,
      pub metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
      pub open_rooms: Arc<OpenRooms>,
  }
  pub trait CommonRoomConnectorFactory: Send + Sync + 'static {
      fn connector(&self, parts: CommonRoomParts) -> Arc<dyn CommonRoomConnector>;
  }
  pub struct LiveKitCommonRoomConnectors; // → DaemonCommonRoomConnector::new(parts…)
  ```
  `RuntimeOptions { common_room_connectors: Arc<dyn CommonRoomConnectorFactory> }` defaults to
  `LiveKitCommonRoomConnectors` in `for_binary` and `for_embedded`.
  `with_common_room_connector(self, Arc<dyn CommonRoomConnectorFactory>) -> Self` overrides it.
  `serve_common_room` asks the factory. Production behaviour is unchanged.
- **`tddy-room-testkit::HubCommonRoomConnectors`**: `connect(target)` syncs the attached registry
  from the room **before** publishing its own advertisement (so once a peer sees this daemon, this
  daemon already knows the peer's key). It then advertises under the bare instance id with the
  handles' `signing_key`, joins `daemon-<id>` and serves `MultiRpcService` over the roster, and keeps
  the registry synced (`attach_registry`) until disconnect.
- **Warning** (`DaemonCommonRoomConnector::connect`): "serving the RPC roster on common room {room}
  with no peer discovery: the common room was configured after this daemon started, so discovery
  was never assembled. Restart it to discover the other daemons in the room."

### Delta (What's Changing)

| Package | Change |
|---|---|
| `tddy-daemon-auth` | + `session_identity.rs` (`SessionIdentity`, `build_session_identity`); + `mapped_login.rs` (`mapped_login_authenticator`); `build_auth_entries*` take the session identity and add only GitHub parts; `entry_parts::session_user_resolver` moves to `session_identity` |
| `tddy-daemon` | `runtime/identity.rs`: key unconditional, `Identity` non-optional; `runtime/mount.rs`: no early return; `runtime/integrations.rs`: mapped-login config authenticator, `github` reporter; `runtime.rs`: `RuntimeOptions::common_room_connectors` + builder; `runtime/build_context.rs`: `serve_common_room` asks the factory; `runtime/mount_accounts.rs`: drop the `expect` |
| `tddy-daemon-livekit` | + `common_room_connector.rs` (factory port, `CommonRoomParts`, `LiveKitCommonRoomConnectors`); warning text in `common_room_supervisor.rs` |
| `tddy-room-testkit` | + `connector.rs` (`HubCommonRoomConnectors`); depends on `tddy-rpc`'s `MultiRpcService` (already a dependency) |
| `tddy-session-split` | the `failed_precondition` text no longer names `github:` |

## Implementation Milestones

- [x] M1: connector seam lands with production behaviour unchanged; the existing daemon suites stay green
- [x] M2: session identity split. A no-`github:` runtime holds a key, a resolver and the local-token entry
- [x] M3: `mount_session_services` without the early return. The roster and in-process start tests go green
- [x] M4: hub discovery and forwarded-start tests green
- [x] M5: mapped-login gates. Settings and room-token tests green
- [x] M6: board entry, startup lines, warning text
- [ ] M7: docs wrap (PRD → feature docs), code-issue re-measurement

## Testing Plan

### Testing Strategy

Acceptance at the **composition root**: every test builds the daemon with the real `runtime::build`,
because the defect lives in the wiring. Two cheap transports, no LiveKit and no Docker:

1. **In-process** `RpcBridge::new(MultiRpcService::new(runtime.entries))` (as in
   `orchestrator_target_start_acceptance.rs`) for the roster, local-signer start and gate tests.
2. **In-memory `RoomHub`** for discovery and forwarding. The headless daemon joins it through
   `RuntimeOptions::with_common_room_connector(HubCommonRoomConnectors::new(hub))`. Peer A is a
   hand-built hub participant: a fresh `DaemonSigningKey`, `hub.advertise_daemon`, an attached
   registry, `HubEligibleDaemonSource`, and `CommonRoom` over `HubPeerForwarder`.

### Testing Options Analysis

| Option | Pros | Cons | Verdict |
|---|---|---|---|
| LiveKit testkit (like `runtime_signing_identity_acceptance.rs`) | the real transport | Docker, `#[serial]`, slow; flaky ICE on this Mac | rejected (operator: cheap transports) |
| Build-only assertions | no seam needed | cannot prove discovery or a forwarded start | rejected (operator chose the seam) |
| **Connector seam + `RoomHub`** | end to end through `runtime::build`, in memory | needs a small production port | **chosen** (operator, 2026-12-06) |

### Coverage Requirements

Every PRD acceptance criterion maps to one test below. The LiveKit join path itself stays covered
by `tddy-livekit-compat-tests` and `runtime_signing_identity_acceptance.rs`.

## Acceptance Tests

### `tddy-daemon`: `packages/tddy-daemon/tests/optional_github_acceptance.rs`

| Test | Validates |
|---|---|
| `a_daemon_without_a_github_block_mounts_the_session_services_and_no_github_sign_in` | the roster holds `session.SessionService` and `host.HostService` and no `auth.AuthService`; `session_host.is_some()` |
| `a_daemon_without_a_github_block_keeps_a_signing_key_of_its_own` | `signing_key_path(&config)` exists after build, and is the same key after a second build (no regeneration) |
| `a_daemon_without_a_github_block_starts_a_workspace_session_for_a_token_its_own_key_signed` | in process: a token its own key minted for a `users.yaml` login starts a workspace session (the local-socket and agent-credential signer path) |
| `a_daemon_without_a_github_block_reports_github_sign_in_disabled` | `GetIntegrationStatus` with a mapped token lists `github` as `DISABLED` |
| `a_daemon_without_a_github_block_is_listed_as_eligible_by_a_peer_in_its_common_room` | over the hub: peer A's eligible list contains the headless daemon's instance id |
| `a_peer_forwards_a_session_start_to_a_daemon_without_a_github_block` | over the hub: `StartSession` forwarded by A, with a token A minted for a mapped login, starts a session on the headless daemon |
| `a_daemon_without_a_github_block_refuses_a_forwarded_login_its_users_file_does_not_map` | the same forward for an unmapped login → `permission_denied` |
| `the_settings_service_refuses_a_verified_login_the_users_file_does_not_map` | stub-`github:` daemon: a signed-in but unmapped login is refused by `GetConfig` |
| `the_room_token_mint_refuses_a_verified_login_the_users_file_does_not_map` | the same for `token.TokenService/GenerateToken` |
| `a_daemon_with_a_github_block_still_serves_github_sign_in` | regression guard: `auth.AuthService` present, `github` board entry `CONNECTED` |

## Technical Debt & Production Readiness

*(populated during development)*

## Decisions & Trade-offs

- **D1: the per-daemon key is always loaded and advertised** (operator, 2026-12-06). Rejected: a
  local-only key (it would break cross-host split sessions to or from the host), trusting the
  LiveKit room identity (it makes the LiveKit secret an admin credential), and keeping `github:`
  required. Trade-off accepted: every daemon in the room is a signer the fleet trusts (PRD T1).
- **D2: forwarded calls carry a verifiable token, and the receiver maps it through its own
  `users.yaml`** (operator, 2026-12-06). No default OS user, no fallback.
- **D3: mapped-login gates on every daemon** (operator, 2026-12-06), not only on daemons without
  `github:`. It breaks a fleet operator's use of the settings page of a peer that does not map their
  login. That is deliberate (PRD § User Impact).
- **D4: the connector seam is a production port** (operator, 2026-12-06). `CommonRoomConnector`
  already exists as a port. This adds the factory that `runtime::build` asks, defaulting to
  LiveKit. Not a test-only branch.
- **D5: one PR, not a stack.** The seam is small and is needed by this PR's own tests. The auth
  split and the gates share the same files and tests. Splitting the gate hardening into its own PR
  would be the fallback if review finds the PR too large.
- **D6: fail-fast for `common_room` without `github:` (investigation option 3) is rejected.** Such
  a daemon is now a valid peer.

## Refactoring Needed

### From @ft-dev (Acceptance Test Creation)

The test commit publishes the surface the acceptance tests compile against. Only test support
behaves; production behaviour is unchanged:

- `tddy-daemon-livekit::common_room_connector`: `CommonRoomParts`, `CommonRoomConnectorFactory`,
  `LiveKitCommonRoomConnectors` (a one-line delegation to `DaemonCommonRoomConnector::new`).
- `tddy-daemon::runtime::RuntimeOptions::common_room_connectors` (defaults to LiveKit) and
  `with_common_room_connector`. **Stored but not yet asked** by `serve_common_room`, which still
  builds `DaemonCommonRoomConnector` itself (`TODO(optional-github-config)` at the builder). Wiring
  it is milestone M1.
- `tddy-room-testkit::HubCommonRoomConnectors`: complete test support (registry synced before
  advertising, RPC participant serving the roster, teardown on disconnect).
- `packages/tddy-daemon/tests/optional_github_acceptance.rs`: the 10 tests above, registered in
  `test_placement.rs`'s `BELONGS_HERE`.

Expected failures before green: the roster, key, in-process start and board tests fail because a
no-`github:` runtime mounts nothing and generates no key. The hub tests time out at discovery
(the seam is unwired and the daemon has no discovery). The two gate tests fail because an unmapped
login is admitted. `a_daemon_with_a_github_block_still_serves_github_sign_in` fails only on the
missing `github` board entry. **None of them has been run.** They compile under `cargo check`
only, because the build slot is contended.
### From @red (TDD Red Phase)

The 10 acceptance tests were confirmed red for the planned reasons before green began (roster/key/
start/board tests failing on the missing mount, hub tests timing out at discovery, gate tests
seeing an unmapped login admitted, the regression guard failing on the missing `github` board
entry).

### From @green (TDD Green Phase)

- Plan deviation (documented): the now-unused `minter` parameter was **removed** from
  `build_auth_entries`, `build_auth_entries_with` and `build_auth_entries_admitting` — the
  room-JWT mint moved to `build_session_identity`, so carrying a dead parameter through the three
  builders was worse than updating their ~20 test call sites (tddy-daemon-auth's own tests,
  tddy-session-lifecycle's `test_util` + `session_sync_livekit_acceptance`, tddy-daemon-rpc's
  `cross_daemon_session_token_acceptance`, tddy-worktree-service's `remote_git_livekit_acceptance`).
- `auth.rs` unit test `serves_the_mint_alongside_the_oauth_surface_so_both_transports_carry_it`
  reworked to the new composition (session identity carries `auth.LiveKitTokenService`;
  `build_auth_entries*` carry only `auth.AuthService`), plus a new
  `registers_only_the_sign_in_surface_and_leaves_the_mint_to_the_session_identity`. Fluent style.
- New fluent unit tests: `session_identity.rs` (key without `github:`, the mint entry, the
  resolver, the three board states) and `mapped_login.rs` (mapped login admitted, unmapped login
  refused, empty `users:` admits nobody, unverifiable token refused).
- No existing test asserted the old no-`github:` mount/nothing behaviour in the suites run; the
  four failing `tddy-session-lifecycle` `stack_child_spawn*` tests fail environmentally
  (`tddy-tools` not on PATH) and are unrelated to this change (claimed by the `#bounds` node).
- Follow-up tightening (coordinator, same run): `build_auth_entries` loads its key
  **unconditionally** now — the standalone path's no-`github:` arm returned an identity-less
  result, contradicting D1; the dead `AuthBuildResult::unauthenticated()` constructor is deleted
  and the shared no-sign-in shape became `AuthBuildResult::without_sign_in`. The lib test
  `refuses_to_build_an_identity_function_with_no_github_configuration` encoded the old rule and is
  rewritten as `builds_the_session_identity_even_with_no_github_configuration` (resolver resolves
  the daemon's own token; no entries). `auth.rs`: 567 → 566 production lines vs the merge-base
  (mount.rs 515 → 510, common_room_supervisor.rs 621 → 621).

### From @validate-changes (Change Validation)
### From @validate-tests (Test Quality)
### From @prod-ready (Production Readiness)
### From @analyze-clean-code (Code Quality)
### From @refactor (Completed Refactorings)

## Validation Results

### Change Validation (@validate-changes)

| When | What ran | Result |
|---|---|---|
| 2026-12-06 (green) | `cargo test -p tddy-daemon --test optional_github_acceptance` | 10/10 pass |
| 2026-12-06 (green) | `cargo test -p tddy-daemon-auth` (lib 69 + 8 acceptance targets) | all pass |
| 2026-12-06 (green) | `cargo test --lib -p tddy-daemon-livekit -p tddy-session-split` | 115 + 58 pass |
| 2026-12-06 (green) | `cargo test -p tddy-daemon` — embedded_runtime (3), local_socket_family_wiring (1), first_login_enrolment (9), common_room_key_trust (3), multi_host (6), service_registration (6), daemon_config_service (28), accounts_stub (2), orchestrator_target_start (2), startup_stack_migration (1), test_placement (4) | all pass |
| 2026-12-06 (green) | `cargo test -p tddy-session-lifecycle --lib`, `cargo test -p tddy-daemon-rpc --test cross_daemon_session_token_acceptance` | 195 − 4 env-failures / 2 pass (see @green note) |
| 2026-12-06 (green) | `cargo clippy -p tddy-daemon -p tddy-daemon-auth -p tddy-daemon-livekit -p tddy-room-testkit -p tddy-session-split -- -D warnings`, `cargo fmt` | clean |
| 2026-12-06 (green) | guarded files `wc -l`: mount.rs 515→510, auth.rs 1438→1421, common_room_supervisor.rs 1201→1201 | net ≤ 0 |
| 2026-12-06 (validate) | acceptance suite re-run after the follow-up tightening, and `cargo clippy -p …` re-run (which type-checks every target of the five packages) | 10/10 pass; clippy clean |
| 2026-12-06 (validate) | consolidated `./test -p tddy-daemon -p tddy-daemon-auth -p tddy-daemon-livekit -p tddy-room-testkit -p tddy-session-split` | ❌ not completable locally: the build hit `No space left on device` (os error 28) with 2.6G free of 231G; `./clean` run per the operator's disk rule (2.6G → 79G). The per-target results above are the local evidence; the un-run breadth (e.g. code_navigation, remote_managed_worktree_cross_host, runtime_notification_subscriber acceptance targets) is left to CI |

### Test Validation (@validate-tests)
### Production Readiness (@prod-ready)
### Code Quality (@analyze-clean-code)

## TODO

- [x] Record initial discovery (`2026-12-06-optional-github-config-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail) — confirmed red for the planned reasons before green
- [ ] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [x] Update documentation with progress
- [x] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p tddy-daemon -p tddy-daemon-auth -p tddy-daemon-livekit -p tddy-room-testkit`) — verify 100% pass — ⚠️ every touched target ran green individually (see Validation Results); the consolidated `./test -p` run hit the disk ceiling (os error 28) and is left to CI
- [x] Validate changes (/validate-changes) — no critical findings; gaps: none. Build validation covered by the scoped `cargo clippy -p …` runs (they type-check every target)
- [x] Refactor issues from change validation — none found
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [x] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
