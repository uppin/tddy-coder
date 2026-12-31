# flat-t4 n33: a daemon's session tokens as a library (#flat-t4 33)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- First slice of n33. `SessionTokens`, the one value a daemon signs and verifies session tokens with, moves to a library
  part, `tddy-daemon-auth/session-tokens`, with the verifier, the key-directory port and the agent-token renewal.
- `tddy-agent-launch`, `tddy-app-debug`, `tddy-session-split`, `tddy-session-lifecycle` and `tddy-daemon-rpc` then name no
  implementation of `tddy-daemon-auth`, their tests included.
- The signing key on disk, GitHub sign-in, the vaults, the room-token mint and the local-socket mint stay where they are.
- No behaviour changes. Every check moves verbatim.

## Rows cut

| Row | From | To |
|---|---|---|
| P12 | `tddy-agent-launch` | `tddy-daemon-auth` |
| P39 | `tddy-app-debug` | `tddy-daemon-auth` |
| P130 | `tddy-daemon-rpc` | `tddy-daemon-auth` |
| P288 | `tddy-session-lifecycle` | `tddy-daemon-auth` |
| P320 | `tddy-session-split` | `tddy-daemon-auth` |

P104 (`tddy-daemon-auth` -> `tddy-service`) stays; see `## Follow-up`.

## Boundaries

- Classes touched: `tddy-daemon-auth` and the five callers (deep modules); `tddy-daemon` (wiring); seven tests-only wiring
  packages. One new package, `tddy-daemon-auth/session-tokens`, class `library`. No class changes.
- New edges, all to libraries: `tddy-daemon-auth/session-tokens` -> `tddy-github/session-token`; the five callers,
  `tddy-daemon-auth`, `tddy-daemon` and the seven test packages -> `tddy-daemon-auth/session-tokens`;
  `tddy-session-lifecycle` -> `tddy-github/session-token`; in tests, `tddy-agent-launch` and `tddy-daemon-rpc` -> the same.
- The new part uses `anyhow`, `async-trait` and `log`. No crate is new to the repository.
- This change **adds no edge from a deep module to the implementation of another** and **no allowlist row**.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`; how a per-user process or an SSH or Coder session is
  authenticated; `local_token.rs`; the token format, its lifetimes, the wire, `daemon.yaml`. None of the five rows needs any
  of these.
- Size (`lines.py`, production / tests):

| Package | Now | After, about |
|---|---|---|
| `tddy-daemon-auth` | 1,560 / 1,882 | 1,380 / 1,750 |
| `tddy-daemon-auth/session-tokens` | - | 190 / 190 |
| `tddy-session-lifecycle` | 20,088 / 44,916 | -15 / -20 |
| `tddy-daemon-rpc` | 25,670 / 40,200 | 0 / -30 |
| `tddy-agent-launch` | 36,144 / 20,991 | 0 / -10 |
| `tddy-session-split` | 4,236 / 2,256 | 0 / -10 |
| `tddy-app-debug` | 2,348 / 1,610 | unchanged |

  Treatment: none. The three packages over the limit do not grow.

## Placement

**Streak:** `#flat-t4`, node 33, slice 1
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/daemon-auth-api`
**Why standalone:** what it needs, the library `tddy-github/session-token`, is on `master`.

## Dependencies

It needs no open PR. Overlaps; whoever lands second rebases:

| PR | Shared files |
|---|---|
| #1620 (n52, draft; planned edits) | `handler_state.rs`, `svc_host_groups.rs`, `exec_tool.rs`, `tddy-daemon/src/runtime/mount.rs`, `tddy-daemon-rpc/tests/support/mod.rs`; `BUILD.bazel` and `Cargo.toml` of `tddy-session-split`, `tddy-session-lifecycle` and `tddy-daemon-rpc`; root `BUILD.bazel`, `Cargo.lock` |
| #1624 (n66, draft; planned edits) | `split_ports.rs`, `split_room_hosting_port.rs`, `handler_state.rs`, `svc_host_builders.rs`; `BUILD.bazel` of `tddy-session-split` and `tddy-daemon-rpc`; `Cargo.lock` |
| #1625 (n48, draft; planned edits) | `handler_state.rs`, `svc_host_groups.rs`, `svc_host_builders.rs`, `runtime/mount_host.rs`; `BUILD.bazel` of `tddy-session-lifecycle` and `tddy-daemon-rpc`; `Cargo.lock` |
| #1627 (n54, draft) | `Cargo.lock` |
| n41 (being planned: the callers of `tddy-github`, P17 P135 P293) | `test_util/signing.rs`, `agent_token_renewal_tests.rs`, `agent_token_file_renewal.rs`, `cross_daemon_session_token_acceptance.rs`, `cancel_actor_principal_acceptance.rs`, `tests/support/mod.rs`; manifests of `tddy-agent-launch`, `tddy-session-lifecycle` and `tddy-daemon-rpc` |

None of them cuts a row of this node. In the shared source files this node edits a field's type or an import line. For n41
it removes two uses of `RealGitHubAuthPort` (`test_util/signing.rs`, `cross_daemon_session_token_acceptance.rs`), and it
leaves every other `tddy_github::` path to that node.

## Draft PR contract

Commit 1 is this plan. Commit 2 deletes `P12.json`, `P39.json`, `P130.json`, `P288.json` and `P320.json`, so `guard_test`
fails on exactly those five edges until `/green` cuts them. No stub code. Do not merge before `/green`.

## Green wave

**Wave:** 1.
**Greenable independently:** yes. Before or after n41, not beside it: the test files above are the same.
**Blocks:** nothing.

## Plan

### 1. New library part `packages/tddy-daemon-auth/session-tokens`

`tddy-daemon-auth-session-tokens`, crate `tddy_daemon_auth_session_tokens`: `BUILD.bazel`, `Cargo.toml`, `README.md`,
`src/`. Registered in `members` of the root `Cargo.toml`, in both package lists of the root `BUILD.bazel`, and in
`crates.json` as a `library`. Its key types are `tddy_github_session_token::{Ed25519SigningKey, Ed25519VerifyingKey}`.

Moved from `signing_key.rs`, bodies and doc comments verbatim:

```rust
#[async_trait]
pub trait KeyDirectory: Send + Sync {
    async fn public_key_for(&self, key_id: &KeyId) -> anyhow::Result<Option<VerifyingKey>>;
}

pub struct StandaloneKeyDirectory;

pub struct DirectorySessionTokenVerifier { local_key_id: KeyId, local_public_key: VerifyingKey, directory: Arc<dyn KeyDirectory> }
impl DirectorySessionTokenVerifier {
    pub async fn verify(&self, token: &str) -> Result<SessionClaims, SessionTokenError>;
    pub fn verify_now(&self, token: &str) -> Result<SessionClaims, SessionTokenError>;
}
#[async_trait]
impl SessionTokenAuthority for DirectorySessionTokenVerifier { .. }

#[derive(Clone)]
pub struct SessionTokens { signer: SessionTokenSigner, verifier: Arc<DirectorySessionTokenVerifier> }
impl SessionTokens {
    pub fn signer(&self) -> &SessionTokenSigner;
    pub fn verifier(&self) -> &Arc<DirectorySessionTokenVerifier>;
}
```

Moved from `agent_token_renewal.rs`, whole:

```rust
pub struct RenewedAgentToken { pub session_token: String, pub expires_at_unix: u64 }
pub enum AgentTokenRenewalRefusal { NotVerified(SessionTokenError), NotSignedHere, NotAnAgentToken, WrongSession }
impl SessionTokens {
    pub fn renew_agent(&self, current: &str, session_id: &str) -> Result<RenewedAgentToken, AgentTokenRenewalRefusal>;
}
```

Moved from `lib.rs`: `pub const AUTH_LOG_TARGET: &str = "tddy_daemon::auth";`, which the verifier logs under.

Two constructors change, because `DaemonSigningKey` reads and writes a file and stays behind:

| Now | Then |
|---|---|
| `DirectorySessionTokenVerifier::new(local: &DaemonSigningKey, directory: Arc<dyn KeyDirectory>)` | `new(local_public_key: VerifyingKey, directory: Arc<dyn KeyDirectory>)`; the id is `KeyId::of(&local_public_key)`, as `DaemonSigningKey` derives it |
| `SessionTokens::new(key: &DaemonSigningKey, directory: Arc<dyn KeyDirectory>)` | `new(signer: SessionTokenSigner, directory: Arc<dyn KeyDirectory>)`; the verifier takes `signer.verifying_key()`, so signer and verifier cannot hold different keys |

One function becomes a method, its body verbatim. It is `session_user_resolver(tokens: &SessionTokens)` in
`session_identity.rs`, `pub(crate)`, and returns the type that `SessionUserResolver` is an alias of:

```rust
    /// (its doc comment: only access-kind tokens authenticate an RPC)
    pub fn login_resolver(&self) -> Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
```

### 2. `tddy-daemon-auth`

- `signing_key.rs` keeps `DaemonSigningKey`, `load_signing_key`, `signing_key_path`, `SIGNING_KEY_FILE` and the posture
  warning. `agent_token_renewal.rs` goes.
- `auth.rs`, `session_identity.rs` and the tests in `mapped_login.rs` call `tokens.login_resolver()`, and
  `SessionTokens::new(key.signer(), ..)`. `session_caller_resolver` stays: `SessionCaller` is the kernel's.
- `lib.rs` drops the moved names from its `pub use` lists. No re-export replaces them.
- `AUTH_LOG_TARGET` by its new path in `auth.rs`, `dev_vault.rs`, `vault_lifetimes.rs`, `first_login_admission.rs`,
  `mapped_login.rs`, `signing_key.rs`.

### 3. The five callers: every use

From `git grep -nE "tddy_daemon_auth|tddy_session_lifecycle::auth"` over `src/` and `tests/`, comments aside. "The key" is
`DaemonSigningKey::load_or_generate_on` over a temporary directory, today's way to an identity in a test.

| Row | File | Uses | Becomes |
|---|---|---|---|
| P12 | `src/agent_token_renewal.rs` | `SessionTokens` (5), `renew_agent` (2) | the library's |
| | `src/agent_token_renewal/agent_token_renewal_tests.rs` | the key, `SessionTokens`, `StandaloneKeyDirectory` | the library's, over a test key |
| | `tests/agent_token_file_renewal.rs` | the same, `verify_now` | the same |
| P39 | `src/caller.rs` | `SessionTokens` (2), `verifier().verify(..)` | the library's |
| P320 | `src/agent_credentials.rs`, `src/coding_agent_wiring.rs`, `src/split_ports.rs` (3), `src/split_session.rs` (2) | `SessionTokens` | the library's |
| | `src/split_session.rs`, unit tests | the key (also `verifying_key()`), `StandaloneKeyDirectory` | a test key; `tokens.signer().verifying_key()` |
| | `tests/split_room_hosting_port.rs` | the same | the same |
| P288 | `src/coding_agent_launcher.rs`, `handler_state.rs`, `svc_host_builders.rs`, `svc_host_groups.rs`, `svc_session_agent_port_adapters.rs` | `SessionTokens` | the library's |
| | `src/lib.rs` | `pub use tddy_daemon_auth::{auth, github_pr_credentials}` | deleted. `auth` has three users: `test_util/signing.rs`, `tddy-daemon/src/runtime/identity.rs`, and one suite of `tddy-daemon-rpc`. `github_pr_credentials` has none |
| | `src/test_util/signing.rs` | the key, `SessionTokens`, `StandaloneKeyDirectory`, and `auth::build_auth_entries_with` for its `user_resolver` | a key from 32 random bytes; `tokens.login_resolver()`, which is what that builder returns. `_key_home` goes |
| | `tests/agent_registry_support/mod.rs`, `tests/project_home_support/mod.rs`, `tests/antigravity_orchestrator_acceptance.rs` | the key, `SessionTokens`, `StandaloneKeyDirectory` | the library's, over a test key |
| P130 | `src/exec_tool.rs`, `src/exec_tool/notification_relay.rs` | `SessionTokens` | the library's |
| | `tests/support/mod.rs` | `impl KeyDirectory for InProcessPeers`; `signing_identity_in(dir)`: the key, `SessionTokens` | the library's; `a_signing_identity()`, a test key of its own per call |
| | `tests/cross_daemon_session_token_acceptance.rs` | `KeyDirectory`, the key, `SessionTokens`, `tddy_session_lifecycle::auth::build_auth_entries_with` for its `user_resolver` | the library's; `tokens.login_resolver()` |
| | `tests/cancel_actor_principal_acceptance.rs` | the key of a stranger | `SessionTokenSigner` over a test key |

- **A test key** is `SessionTokenSigner::new(Ed25519SigningKey::from_bytes(&[n; 32]))`, as the unit tests of
  `tddy-github/session-token` have it. Two daemons of one test have different bytes. `a_signing_identity()` takes the next
  byte under the lock of `announced_keys`; its callers are the two host builders and `cross_host_watch_acceptance.rs` (2),
  each with a fresh directory today, so none of them relies on finding the same key again.
- **`test_util/signing.rs` is compiled into the library**, so no constant key goes there. It takes the bytes of two
  `Uuid::new_v4()`; the crate has `uuid` with `v4`. The key it has today is random too.
- `src/coding_agent_launcher.rs` and the like change one path. No signature of a caller changes, no `Option` becomes a value.

### 4. The wiring and its tests

- `tddy-daemon`: imports in `common_room_key_directory.rs`, `credential_sync.rs`, `runtime/identity.rs` (which also names
  `tddy_daemon_auth::build_token_service_entry` directly), `runtime/mount.rs`, `runtime/mount_host.rs`.
- `SessionTokens::new(key.signer(), ..)` and the import, with the real `DaemonSigningKey` kept:
  - `tddy-daemon/tests`: `common_room_key_trust_acceptance.rs`, `remote_managed_worktree_cross_host_acceptance.rs`,
    `session_room_cross_host_acceptance.rs`, `split_session_resume_acceptance.rs` (2);
  - `tddy-daemon-auth`: `tests/auth_storage_posture_warning_acceptance.rs`,
    `tests/per_daemon_signing_identity_acceptance.rs` (`DirectorySessionTokenVerifier::new(daemon.verifying_key(), ..)`),
    `whole/wiring-tests/tests/support/mod.rs` (2), `token_mint_acceptance.rs` (import);
  - `tddy-daemon-rpc/whole/wiring-tests`: the lifecycle, placement and seatbelt suites of `sandboxed_codebase_*`;
  - `tddy-session-lifecycle/whole`: `jail-tests` (2), `tools-cli-tests` `session_sync_livekit_acceptance.rs` (import),
    `wiring-tests` `session_room_acceptance.rs`;
  - `tddy-session-split/whole/wiring-tests` `split_agent_wiring_acceptance.rs`;
  - `tddy-worktree-service/whole/wiring-tests` `remote_git_livekit_support/mod.rs` (import).

### 5. Suites

No suite moves between packages except inline unit tests, which go with their code:

| Tests | From | To |
|---|---|---|
| 5 of the renewal | `tddy-daemon-auth/src/agent_token_renewal.rs` | the library, over test keys |
| `refuses_a_peer_token_whose_key_the_directory_cannot_answer_for_without_waiting` | `tddy-daemon-auth/src/signing_key.rs` | the same |

Their assertions stay. New in the library, over checks that only suites with a whole daemon cover today: `login_resolver`
refuses a refresh token and a token of an unknown key; a directory whose lookup fails gives `UnknownKeyId`; an agent token of
a peer the directory **does** know is refused with `NotSignedHere` (today's test stops one check earlier).

### 6. Manifests, lock and docs

- `BUILD.bazel` and `Cargo.toml` of the five callers drop `tddy-daemon-auth` and gain the part. `Cargo.lock` through
  `//:crates_repin`, never by hand. The lists in `bazel/acceptance/` name no moved label.
- Doc comments that name `tddy_daemon_auth::{SessionTokens, KeyDirectory, DirectorySessionTokenVerifier}` get the new path:
  `tddy-agent-launch`, `tddy-session-split`, `tddy-daemon-rpc`, and `authority.rs` and `claims.rs` of
  `tddy-github/session-token`.
- At wrap: `packages/tddy-daemon-auth/docs/auth-service.md` (module table, § `SessionTokens`, test table) and its
  `README.md`; `docs/ft/daemon/auth-livekit-services.md`; `docs/ft/daemon/session-auth.md` (key files);
  `packages/tddy-github/docs/session-token.md`; `packages/tddy-daemon/docs/daemon-endpoint.md`;
  `packages/tddy-session-tool-client/docs/session-token-renewal.md`; `packages/tddy-daemon-livekit/docs/livekit-service.md`;
  `packages/tddy-session-lifecycle/docs/module-layout.md` (the `pub use` line); `packages/tddy-app-debug/docs/architecture.md`;
  the path in `docs/dev/todo/2026-11-28-orchestrator-dead-end-on-expired-token.md`.

## What must stay exactly as it is

The reviewer's list. Each is a move or an import, and the diff should show it as one.

- `verify`: read the `kid`; the local key without a lookup; an unknown key, or a lookup that fails, is `UnknownKeyId`; then
  signature and expiry against the clock.
- `verify_now`: one poll; a pending lookup refuses.
- `renew_agent`: verified, signed here, an agent's access token, for this session, in that order.
- `login_resolver`: only `TokenKind::Access`.
- A daemon that holds no `SessionTokens` refuses as today, with today's words: `split_ports.rs` `session_tokens()` and
  `exec_tool/agent_token_renewal.rs` (`failed_precondition`), `notification_relay.rs` `token_for` and
  `refuse_a_call_without_a_relay_token` (refused), `carries_the_agent_principal` (`false`). `bearer_of` answers `Person` for
  a token it cannot verify; that is today's answer and is not part of this change.

## Decisions

- **A library, not an `:api` with a `SessionTokens` port**, which is what the node map had. The code decides it:
  - What the five callers share is stateless: a signer, a public key, and rules over signed claims. It does no I/O and keeps
    nothing between calls; the one lookup is a port the wiring fills. `tddy-github/session-token`, the library below it, is of
    the same kind and reads the same clock. The guide makes a part a library when it is stable and more than one module uses
    it: five do, and the verifier has kept its rules since September.
  - An api holds no behaviour, so a port would leave the checks in `tddy-daemon-auth`. Eleven test files of deep modules need
    tokens that really verify, and whole suites stand on them. They would need a double, and a library for tests may not
    depend on an api. That double would be **a second copy of the authentication rules**, and the renewal suites of
    `tddy-agent-launch` would test the copy.
  - With the library, tests and production run the same checks. There is also no injection to forget, so no new way to a
    daemon that runs without them.
- **The renewal goes with it.** It is an inherent method of `SessionTokens`, and four checks on the same claims. Left behind,
  it would need a port for one function.
- **Not into `tddy-github/session-token`.** That crate says it owns neither key material nor key distribution, and clients
  such as `tddy-session-tool-client` link it. A key directory and a daemon's own signer have no place there.
- **`KeyDirectory` lives with the verifier that calls it**, not in a contract of its own: one trait, one method, one consumer.
- **`DaemonSigningKey` stays.** It creates the key, writes it at mode `0600` and refuses an exposed one. That is I/O and
  policy. Hence the two constructors that take a signer and a public key.
- **`login_resolver` is public now.** The function was reachable before through `build_auth_entries_with`, which two test
  helpers called with a GitHub provider only to get it. No new caller in production.
- **No fallback and no new `Option`.** Existing `None` branches are listed above and stay.
- **P104 is left out**, though it fits by size. It is the other direction of the crate, shares no file with the five rows'
  callers, and its fix decides who applies the gate of `token.TokenService`. That deserves a review of its own.
- **Contract self-review:** every use in the five callers, tests included, has a line in step 3, and each is in the library
  or falls away. The re-exports of `tddy-session-lifecycle` were traced to their users. Uses in `whole/` packages stay
  legal, since those are wiring. No row cascades, and no row needs a change to how a per-user process or an SSH or Coder
  session is authenticated. Nothing was built.

## Follow-up

- **n33b daemon-auth-token-service** (P104). Eight of the uses are names of `tddy-service-interface` under a `tddy_service::`
  path (`proto::{auth, token, local_token}`, the three `*ServiceServer`s, `participant_identity`). What is left is
  `TokenServiceImpl::authenticated`, `TokenProvider` and the alias `SessionTokenAuthenticator`: a port for the gated mint,
  which `build_token_service_entry` is handed. The gate is a required argument of that port, never an `Option`, so that a
  mint without one cannot be built. `CommonRoomSwitch` keeps its own gate in front. Settle where `TokenProvider` lives with
  n54b, whose `tddy-coder` uses it too.

## TODO

- [ ] 1. the library part, with its unit tests
- [ ] 2. `tddy-daemon-auth`
- [ ] 3. the five callers and their tests
- [ ] 4. the wiring and its tests
- [ ] 5. manifests, `Cargo.lock`, doc comments; `guard_test` green
- [ ] 6. wrap the docs
