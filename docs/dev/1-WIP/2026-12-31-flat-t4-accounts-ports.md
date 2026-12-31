# flat-t4 n34b: the pure account rules as a library part (#flat-t4 34b)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-daemon-rpc` and `tddy-session-lifecycle` stop naming `tddy-accounts`, tests included.
- What they use is pure: the names a vault record is read by, the rules that turn records into an identity or a provider
  account, and the GitHub hostname of a remote. It moves to a library part, `tddy-accounts/records`.
- No behaviour changes: the code moves as it is, and the daemon attaches the same accounts service to the same port.

## Rows cut

| Row | From | To |
|---|---|---|
| P121 | `tddy-daemon-rpc` | `tddy-accounts` |
| P279 | `tddy-session-lifecycle` | `tddy-accounts` |

**P7 (`tddy-agent-launch`) is left to node 34c.** Agent launch also lists and stamps vault records through
`SessionVaultAccountStore` and runs `settle_vault`. Both need a port, a double for the suites and a new type on every host
that is given vaults. This PR moves agent launch's pure uses too, so 34c starts from the two ports only.

## How large it is

By grep on `5cff3c985`:

- Outside `tddy-accounts`, about 40 files change an import: 16 in `tddy-agent-launch`, 16 in `tddy-session-lifecycle` and its
  test parts, 5 in `tddy-daemon-rpc` and its wiring tests, 5 in `tddy-daemon`. Four more crates change a doc comment.
- Files that build a session host: 142 call `DaemonSessionHost::new`. **None changes**: no constructor, builder or field does.
- `attach_provider_accounts` has one caller, `tddy-daemon/src/runtime/mount_accounts.rs`; no suite calls it.
- **A compile-only implementer can do it.** Everything is a moved item or an import, and the compiler finds each one. CI runs
  the suites. Locally: the five moved suites, which take seconds, and the guard.

## Boundaries

- Classes touched: `tddy-accounts`, `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle` (deep modules);
  `tddy-daemon` (wiring); the tests-only wiring parts of the session crates and of `tddy-accounts`.
- New package: `packages/tddy-accounts/records`, crate `tddy-accounts-records`, class **library**. It keeps nothing, does no
  I/O and answers from its arguments. `README.md` and `crates.json` say so.
- New edges, all to a library or a contract:
  - `tddy-accounts/records` -> `//packages/tddy-credentials/contract:tddy-credentials-contract`
  - `tddy-accounts`, `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle`, `tddy-daemon` and the test parts that
    name a moved item -> `//packages/tddy-accounts/records:tddy-accounts-records`
  - `tddy-daemon-rpc`, `tddy-session-lifecycle` -> `//packages/tddy-accounts/api:api`
- It adds no edge from a deep module to the implementation of another, and no allowlist row. No external crate is new.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-accounts` | 2,284 / 3,056 | 1,550 / 2,000 |
| `tddy-accounts/records` | new | 750 / 1,060 |
| `tddy-agent-launch` | 36,164 / 18,940 (over the limit) | the same |
| `tddy-daemon-rpc` | 27,108 / 22,707 (over the limit) | 27,080 / 22,707 |
| `tddy-session-lifecycle` | 20,507 / 39,308 (over the limit) | the same |
| `tddy-daemon` | 6,995 / 18,228 | 7,030 / 18,228 |

  Treatment of the packages over the limit: none. They change imports only; splitting them is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 34b
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/accounts-ports`
**Why standalone:** its need, node 34 (vault ports), is on `master`.

## Dependencies

It needs no open PR. Expected overlap:

| PR | Files |
|---|---|
| #1651 (n43, in progress) | `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle`; `Cargo.lock`; `tddy-daemon-rpc/src/exec_tool/work_item_git_tools/git_work.rs`; the hosts in `agent_registry_support/mod.rs`, `harness_clis_support/mod.rs` and the suites it moves |
| #1655 (n37b, planned) | `tddy-session-lifecycle/tests/agent_registry_support/mod.rs`; `BUILD.bazel` of `tddy-session-lifecycle` and its parts |
| n47b (planned) | `BUILD.bazel` of `tddy-agent-launch` |

This PR's edits there are one line each. Whichever lands second rebases.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P121.json` and `P279.json` are deleted. `guard_test` was run and fails on exactly those two edges.
- No stubs are pushed.

## Green wave

Any time. One lane. Before 34c.

## Plan

### 1. `tddy-accounts/records`

`tddy_credentials_api::api::…` becomes `tddy_credentials_contract::…`; nothing else in a moved body changes.

| From `tddy-accounts/src` | Moves |
|---|---|
| `identity.rs` | all of it: `PROVIDER_GITHUB`, `GitIdentity`, `ActingIdentity`, `ActingToken`, `IdentityError`, `git_identity_of`, `acting_token`, `acting_identity` |
| `resolver.rs` | all of it: `AccountResolution`, `resolve_account` |
| `local_gh.rs` | all of it: `LocalGhError`, `github_hostname_of`, `local_gh_git_identity` |
| `linking.rs` | `META_SUBJECT_ID`, `META_SUBJECT`, `LinkedIdentity` |
| `provider_account.rs` | `WireProtocol`, `PresetEndpoint`, `ProviderPreset`, `ProviderEndpoints`, `ProviderAccountError`, `presets`, `preset`, `endpoints_for`, `account_id_for`, `unclaimed_account_id`, `ProviderAccount` with its methods, `META_DEFAULT_FOR`, `default_account_for`, `defaults_of`, and the unit tests of these |

```rust
pub fn git_identity_of(subject_id: &str, login: &str) -> GitIdentity;
pub fn acting_token(assignments: &[(ProviderId, AccountId)], provider: &ProviderId, held: &[CredentialRecord]) -> Result<ActingToken, IdentityError>;
pub fn acting_identity(assignments: &[(ProviderId, AccountId)], provider: &ProviderId, held: &[CredentialRecord]) -> Result<ActingIdentity, IdentityError>;
pub fn resolve_account(assignments: &[(ProviderId, AccountId)], provider: &ProviderId, held: &[CredentialRecord]) -> AccountResolution;
pub fn github_hostname_of(git_url: &str) -> Result<String, LocalGhError>;
pub fn local_gh_git_identity(login: &str, id: u64) -> GitIdentity;
pub fn endpoints_for(preset: &ProviderPreset, anthropic_base_url: Option<&str>, openai_base_url: Option<&str>) -> Result<ProviderEndpoints, ProviderAccountError>;
pub fn account_id_for(preset: &ProviderPreset, label: &str) -> AccountId;
pub fn unclaimed_account_id(wanted: &AccountId, held: &[CredentialRecord]) -> AccountId;
pub fn default_account_for(held: &[CredentialRecord], harness: &str) -> Option<AccountId>;
pub fn defaults_of(record: &CredentialRecord) -> Vec<String>;
```

- Stay in `tddy-accounts`: the traits `ProviderModelProbe`, `ProviderAccountStore`, `RouteSupport` and
  `ProviderAccountDefaults`, the rest of `linking.rs` (`record_for_link`, `stamped_record`, `removal_allowed`, the linker
  traits), the store, the gate and the service.
- `tddy-accounts` drops its `pub use` lines of the moved items. There is no compatibility re-export.
- Its own users take the new path: `vault_store.rs`, `coder_account.rs`, `linking.rs`, `service.rs`,
  `service/{account_answers,link_answers,link_progress,provider_routes}.rs`.

### 2. `tddy-daemon-rpc` (P121)

| File | Becomes |
|---|---|
| `src/exec_tool/vault_pre_gate.rs` | `VaultOperation` from `tddy_accounts_api::api`, `PROVIDER_GITHUB` from the records |
| `src/exec_tool/work_item_git_tools/git_work.rs`, `src/exec_tool/work_queue_tools/stack_tools.rs` | `VaultOperation` from the api |
| `src/families.rs` | keeps the trait `ProviderAccountsPort`; its `impl<S: AccountStore> … for AccountsServiceImpl<S>` moves to `tddy-daemon` |
| `src/work_queue/guards.rs` | the doc comment |
| `whole/wiring-tests/tests/work_item_git_tools_acceptance.rs` | `META_*`, `PROVIDER_GITHUB` from the records |

In `tddy-daemon/src/runtime/mount_accounts.rs`, a newtype over the `Arc` of the accounts service implements
`ProviderAccountsPort`, because neither the trait nor the service is the daemon's own. Its two methods are the two bodies of
`families.rs`: one call of `list_provider_routes` or `list_provider_account_models`. It wraps the instance the RPC serves, as
today.

### 3. `tddy-session-lifecycle` (P279)

| File | Becomes |
|---|---|
| `src/passphrase_notices.rs`, `src/connection_service/svc_session_vault_settle_wiring.rs`, `tests/passphrase_notices_acceptance.rs` | `VaultOperation`, `VaultPassphraseAsker` from the api |
| `src/connection_service/svc_trunk_watch_wiring.rs` | `github_hostname_of` from the records |
| `src/connection_service/stack_child_spawn_tests.rs`, `tests/tool_session_git_identity.rs` | `META_*`, `PROVIDER_GITHUB` from the records |
| `tests/agent_registry_support/mod.rs`, `tests/harness_clis_support/mod.rs` | `ProviderAccount`, `endpoints_for` from the records |
| `whole/jail-tests` (2 files), `whole/tools-cli-tests` (1), `whole/wiring-tests` (5) | the same items from the records; what they use of the vault store stays |

### 4. The other callers of the moved items

- `tddy-agent-launch/src`: `default_route_tests`, `harness_profile_request_tests`, `harness_profile_start_tests`,
  `provider_account_lookup` and its tests, `session_acting_identity`, its `local_gh` and its tests, `session_git`,
  `session_provider_route` and its tests, `tab_jail_launch_tests`, `tool_session_route_tests`; `tests/`:
  `agent_git_ssh_acceptance`, `session_git_identity`, `target_agent_git_ssh_acceptance`. The edge P7 stays.
- `tddy-daemon`: `src/account_linking.rs`, `src/provider_model_probe.rs`, `src/runtime/github_ports.rs`,
  `tests/provider_model_probe.rs`, `tests/provider_route_listing_acceptance.rs`.
- Doc comments that name a moved path: `tddy-github/src/pr_api.rs`, `tddy-tools/src/github_credential.rs`,
  `tddy-toolcall/src/toolcall/github_token_client.rs`, `tddy-projects/api/project.rs`,
  `tddy-agent-backend/src/provider_route/codex.rs`.

### 5. Suites

- Move to `tddy-accounts/records/tests`, unchanged but for imports: `acting_identity_unit`, `acting_token_unit`,
  `local_gh_unit`, `account_resolution_acceptance`, `project_resolved_identity_acceptance`.
- Stay and change imports: `account_link_attempt_lifetime`, `account_linking_acceptance`, `account_linking_unit`,
  `provider_account_defaults_acceptance`, `provider_accounts_acceptance`, `provider_routes_acceptance`, and
  `vault_store_acceptance` in the wiring tests.
- No suite of `tddy-daemon-rpc` or `tddy-session-lifecycle` moves.
- New: the daemon's adapter answers `provider_routes` and `provider_account_models` from the service it wraps. Today's `impl`
  has no test of its own.

### 6. Manifests and docs

- The new package: `BUILD.bazel`, `Cargo.toml`, `README.md`; the workspace members; the two lists in the root `BUILD.bazel`; its
  row in `crates.json`; `Cargo.lock`.
- `tddy-daemon-rpc` and `tddy-session-lifecycle` lose `//packages/tddy-accounts`. Their `Cargo.toml` keeps `tddy-accounts` with a
  comment, because the api is no Cargo package of its own.
- `bazel/acceptance/{service-clients,flat-api-service-interface,flat-api-ssh-key-api,flat-dependencies-policy}.txt`: labels of
  the moved suites. `packages/tddy-accounts/docs/{github-identity-resolution,provider-accounts}.md`: where the rules live.
- For `/green`: `//tools/flat-dependencies:all`, the test targets of `tddy-accounts/records`, and every test target of the callers
  built.

## Decisions

- **Split by row.** P121 and P279 need moved values and one adapter. P7 needs two ports, a double and a changed host type.
  Together they would be a 4/5 whose risky half hides in the import noise of the other.
- **A library part, not the api.** The suites of two deep modules build records with these rules, and an interface holds no
  behaviour. A library may be named by all of them. `tddy-daemon-auth/session-tokens` and `tddy-sandbox/rules` are the
  same form.
- **A library may hold these rules.** They choose an account from the records they are handed, and refuse when none or several
  fit. That is a function of the arguments: no clock, no store, no I/O.
- **The provider-account rules move too.** Two fixtures of `tddy-session-lifecycle` build provider accounts; without them P279
  stays.
- **`ProviderAccountsPort` stays where it is, its `impl` moves.** Moving the trait to the accounts api would make that api
  depend on `tddy-service-interface`, and three other apis name the accounts api.
- **Self-review of the contract (2026-12-31):** commit 2 deletes two files. Each file that a grep for `tddy_accounts` finds in the
  two crates and their parts has a line in steps 2 and 3. The wiring parts may keep `tddy-accounts`. Not proven until
  `/green` compiles it: that no private helper of `provider_account.rs` is shared by the half that moves and the half that stays.

## TODO

- [ ] Records part and its suites.
- [ ] `tddy-accounts` and the callers of step 4.
- [ ] P121 with the daemon's adapter and its test; P279.
- [ ] `lines.py`; numbers corrected here. Manifests, acceptance labels, docs; guard green with the two rows gone.
- [ ] Follow-up **34c** (`feature/flat-t4/accounts-launch-ports`): P7, a port for the vault records and one for the vault gate.
