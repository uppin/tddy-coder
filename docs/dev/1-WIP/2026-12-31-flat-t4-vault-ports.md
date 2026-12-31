# flat-t4 n34: callers hold the credential vaults as ports (#flat-t4 34)

**Type**: Refactor
**Complexity**: 3/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-session-lifecycle` stop naming `tddy-credentials`, tests included. They
  hold the vaults as `CredentialVaults` and the throttle as `UnlockGate`, the ports the api already has.
- The port gets the one method it lacks. An in-memory vault for tests is added, held to the same suite as the real one.
- No behaviour changes in a daemon: it builds the same `SessionVaults` and `UnlockThrottle` and hands out the same `Arc`s.

First of two PRs for node n34. The second, **34b**, cuts the three rows to `tddy-accounts` (see Decisions).

## Rows cut

| Row | From | To |
|---|---|---|
| P11 | `tddy-agent-launch` | `tddy-credentials` |
| P129 | `tddy-daemon-rpc` | `tddy-credentials` |
| P287 | `tddy-session-lifecycle` | `tddy-credentials` |

Left out, for 34b: P7 (`tddy-agent-launch`), P121 (`tddy-daemon-rpc`), P279 (`tddy-session-lifecycle`), all to `tddy-accounts`.

## Boundaries

- Classes touched: `tddy-credentials`, `tddy-agent-launch`, `tddy-daemon-rpc`, `tddy-session-lifecycle` (deep modules);
  `//packages/tddy-credentials/api:api` (interface); `tddy-daemon` (wiring); the tests-only wiring parts of
  `tddy-session-lifecycle` and `tddy-daemon-rpc`.
- New packages: `tddy-credentials/contract` (contract) and `tddy-credentials/testing` (library for tests). Each gets a row in
  `crates.json`. No new allowlist row.
- No external crate new to the workspace. The contract uses `serde`, `subtle`, `thiserror` and `zeroize`, which the api uses today.
- `tddy_credentials_api::api::*` keeps every path. `tddy-remote-shell/api` and `tddy-credential-sync/api` name it and do not
  change.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, `tddy-accounts`, every proto, the vault's file format.
- Size (`lines.py`, production / tests; "after" is an estimate):

| Package | Now | After, about |
|---|---|---|
| `tddy-credentials` | 1,549 / 1,847 | 1,555 / 1,860 |
| `//packages/tddy-credentials/api:api` | 396 / 31 | 20 / 0 |
| `tddy-credentials/contract` | new | 400 / 31 |
| `tddy-credentials/testing` | new | 330 / 0 |
| `tddy-agent-launch` | 36,255 / 20,762 (over the limit) | 36,255 / 18,900 |
| `tddy-daemon-rpc` | 26,547 / 34,169 (over the limit) | 26,547 / 34,160 |
| `tddy-session-lifecycle` | 20,418 / 39,535 (over the limit) | 20,418 / 39,150 |
| `tddy-session-lifecycle/whole/wiring-tests` | 0 / 3,742 | 0 / 5,850 |

  Treatment of the packages over the limit: production does not grow, and tests leave all three. Splitting them is not this
  node's work.

## Placement

**Streak:** `#flat-t4`, node 34
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/vault-ports`
**Why standalone:** the ports it uses are on `master`; 34b follows it once it lands.

## Dependencies

It needs no open PR. It edits files that these PRs edit too, mostly a type in one line each:

| PR | Files expected to overlap |
|---|---|
| #1637 (n23d) | `tddy-daemon-rpc/src/`: `exec_tool.rs`, `work_queue.rs`; `tests/support/mod.rs`; the `BUILD.bazel` and `Cargo.toml` of `tddy-daemon-rpc`; `tddy-daemon/src/runtime/mount_host.rs` |
| #1641 (n70) | `tddy-agent-launch/src/launch_ports.rs`; `handler_state.rs`; `tddy-session-lifecycle/whole/wiring-tests` (`BUILD.bazel`, `Cargo.toml`); the manifests of `tddy-agent-launch`, `tddy-session-lifecycle` |
| #1642 (70b) | `tddy-daemon-rpc/src/`: `exec_tool.rs`, `work_queue.rs`; `tests/support/mod.rs` |
| #1651 (n43) | `launch_ports.rs`, `handler_state.rs`, `svc_host_groups.rs`, `mount_host.rs`, `tddy-session-lifecycle/whole/wiring-tests` |

Landing order: **#1637 and #1641, then this PR, then #1642 and #1651 in any order.** If this one is green first it can land
first; the others then change one type at each place.

## Draft PR contract

- [ ] Commit 1: this changeset.
- [ ] Commit 2: `P11.json`, `P129.json` and `P287.json` are deleted. `guard_test` then fails on exactly those three edges.
- No stubs are pushed.

## Green wave

Now, or after #1637 and #1641. One lane.

## Plan

### 1. The contract and the api

- `tddy-credentials/api/{hex,ports,record,secret,sessions,throttle,vault}.rs`, and `ProviderId` and `AccountId` of its
  `mod.rs`, move to `tddy-credentials/contract/src/`, unchanged. The api's `mod.rs` becomes `pub use tddy_credentials_contract::{..}`
  with today's names. Reason: the test double below may name a contract, and not an api.
- `CredentialVaults` has these methods today, and they keep their signatures: `state`, `use_open`, `holds_pending`,
  `discard_pending`, `github_rejection`, `retain`, `sign_in_without_credential`, `unlock`, `create`, `reset`, `reopen`,
  `forget`, `open_from_prompt`, `pending_lifetime`, `idle_lifetime`, `expire_pending`, `evict_idle`. One is added:

```rust
/// Note that GitHub refused `subject`'s stored credential, and what it said.
fn record_github_rejection(&self, subject: &str, problem: &str);
```

- `src/ports.rs`: `SessionVaults` implements it with its method of the same name. It is the only implementer.
- `CredentialVault` (`put`, `get`, `list`, `remove`) and `UnlockGate` (`turn`, `allow`, `record_outcome`) do not change.

### 2. The vault for tests, `tddy-credentials/testing`

```rust
/// The vaults of a daemon, held in memory: no file, no key derivation.
pub struct InMemoryVaults { .. }
impl InMemoryVaults {
    /// No subject has a vault yet.
    pub fn empty() -> Arc<Self>;
    /// `subject`'s vault is open and holds `records`.
    pub fn open_for(subject: &str, records: Vec<CredentialRecord>) -> Arc<Self>;
    /// `subject`'s vault exists under `passphrase`, holds `records`, and is locked.
    pub fn locked_for(subject: &str, passphrase: &str, records: Vec<CredentialRecord>) -> Arc<Self>;
}
impl CredentialVaults for InMemoryVaults { .. }
/// What every `CredentialVaults` must do; the crates that implement it run it.
pub mod contract_suite { .. }
```

- It answers `state`, `use_open`, `retain`, `unlock`, `create`, `open_from_prompt`, both rejection methods, and the four
  methods of `CredentialVault`. The others panic with their name: no suite that uses it calls them. A wrong passphrase is
  `VaultError::Locked`.
- `contract_suite` covers what both share: the three states, the order of `list`, `put` that replaces, `remove` of a record that
  is not held, a wrong passphrase, and when a rejection is cleared. A test of `tddy-credentials` runs it on `SessionVaults`, and
  one of the testing package on `InMemoryVaults`.

### 3. Callers

`SessionVaults` becomes `dyn CredentialVaults` and `UnlockThrottle` becomes `dyn UnlockGate`. All other names
(`AccountId`, `CredentialRecord`, `ProviderId`, `SecretString`, `VaultState`) come from `tddy_credentials_api::api`.

| Crate | File | Item |
|---|---|---|
| `tddy-agent-launch` | `launch_ports.rs` | `LaunchSessions.vaults: Option<Arc<dyn CredentialVaults>>`, `.unlock_throttle: Option<Arc<dyn UnlockGate>>` |
| | `session_acting_identity.rs` | `project_github_token`, `SessionAccountAccess::{new, for_subject}` and its field take `Option<Arc<dyn CredentialVaults>>`; the cast in `vault_store` goes; `report_github_rejection` calls the new method |
| | `session_vault_settle.rs` | the two fields and `SessionVaultSettle::new(vaults: Arc<dyn CredentialVaults>, throttle: Arc<dyn UnlockGate>, ..)` |
| | `start_vault_unlock.rs` | `StartVault { vaults: &'a dyn CredentialVaults, throttle: &'a dyn UnlockGate, .. }` |
| | `provider_account_lookup.rs`, `coder_target.rs` | paths only |
| `tddy-session-lifecycle` | `handler_state.rs` | `credential_vaults() -> Option<Arc<dyn CredentialVaults>>`; `launch_sessions()` |
| | `svc_host_groups.rs` | `installs.credential_vaults`, `installs.unlock_throttle` |
| | `svc_host_builders/svc_credential_builders.rs` | `with_credential_vaults(Arc<dyn CredentialVaults>)`, `with_unlock_throttle(Arc<dyn UnlockGate>)` |
| | `svc_trunk_watch_wiring.rs` | `HostVaults(RwLock<Option<Arc<dyn CredentialVaults>>>)`, its `put` and `get` |
| | `coding_agent_launcher.rs` | `DaemonLauncherDeps.vaults` |
| | `test_util/github_doubles.rs` | paths only |
| `tddy-daemon-rpc` | `exec_tool.rs`, `work_queue.rs` | field `credential_vaults` of the two handlers |
| | `exec_tool/work_queue_tools/stack_tools.rs`, `work_queue/schedule_watch.rs` | field and parameter `vaults` |

- `tddy_accounts::settle_vault` and `SessionVaultAccountStore::new` take the ports already, so `tddy-accounts` does not change.
- Wiring: `tddy-daemon` keeps the concrete `Arc<SessionVaults>` in `runtime/identity.rs`, `runtime.rs` and
  `host_roster_wiring.rs`. An `Arc` handed to a parameter coerces. `runtime/mount_host.rs` (407) hands an `Option`
  to `DaemonLauncherDeps` and maps it. No caller in the wiring reads the vaults back from the host.

### 4. Suites

They keep every assertion.

- **Use `InMemoryVaults`**, because the vault is only where their record comes from:
  - `tddy-agent-launch/src/`: `default_route_tests`, `harness_profile_request_tests`, `harness_profile_start_tests`,
    `session_acting_identity_tests`, `session_provider_route_tests`, `tool_session_route_tests`. They test private items and
    cannot move.
  - `tddy-session-lifecycle`: `src/connection_service/stack_child_spawn_tests.rs`, `tests/agent_registry_support/mod.rs`,
    `tests/harness_clis_support/mod.rs`, `tests/tool_session_git_identity.rs`.
  - `tddy-daemon-rpc/src/exec_tool/work_queue_tools/tests.rs`.
- **Move to `tddy-session-lifecycle/whole/wiring-tests`**, because their subject is unlocking a real vault, with its throttle:
  - from `tddy-agent-launch/tests/`: `peer_vault_unlock_end_to_end_acceptance`, `resume_vault_unlock_acceptance`,
    `session_github_token_vault_unlock_acceptance`, `start_vault_unlock_acceptance`;
  - from `tddy-session-lifecycle/tests/`: `background_vault_reads_never_prompt_acceptance`, `trunk_watch_vaults_acceptance`.
- **Paths only**: `provider_account_lookup_tests`, `tab_target_shell/tests.rs`; `coder_agent_launch_acceptance`,
  `coder_agent_launch_on_path_acceptance`, `session_git_identity`, `target_agent_tab_acceptance`,
  `target_shell_tab_acceptance`; `orchestrator_target_start_acceptance`.
- `tddy-daemon-rpc/tests/support/mod.rs` (917) takes `Arc<dyn CredentialVaults>`; its caller in the wiring part keeps the real one.
- `agent_registry_support` is compiled into three wiring parts (`wiring-tests`, `worktree-tests`, `tools-cli-tests`): they get
  the testing package.
- New: `SessionAccountAccess::report_github_rejection` through the port, and the contract suite on both implementers.

### 5. Manifests and docs

- `BUILD.bazel` of the three callers: `//packages/tddy-credentials` goes, `//packages/tddy-credentials/api:api` is there, and
  the testing package is a `dev_deps`. `Cargo.toml` keeps `tddy-credentials` with a comment where only the api is named.
- Root `Cargo.toml` and `BUILD.bazel` name the two packages; `crates.json` gets their classes.
- `bazel/acceptance/`: 15 lists name the six moved suites; the labels change in each.
- Docs: `docs/credential-store.md` of `tddy-credentials`; `docs/module-layout.md` of `tddy-agent-launch`;
  `docs/session-service.md` of `tddy-session-lifecycle`.
- For `/green`: `//tools/flat-dependencies:all`; units and suites of `tddy-credentials`, `tddy-accounts`, `tddy-agent-launch`,
  `tddy-daemon-rpc`; the wiring parts above; every test target of `tddy-session-lifecycle` and `tddy-daemon` built.

## Decisions

- **Node n34 is two PRs, credentials first.** Here the ports exist and the work is types and suites. `tddy-accounts` has no
  port for what the callers use, so its rows are another kind of work. Each PR leaves a working daemon.
- **34b, `feature/flat-t4/accounts-ports`: P7, P121, P279.** What it starts from:
  - ports needed: listing and stamping a session's accounts (`SessionVaultAccountStore::{list, stamp_account_identity}`) and
    `settle_vault`, given to `SessionAccountAccess`, `SessionVaultSettle` and `StartVault`;
  - to place: `acting_identity`, `acting_token`, `git_identity_of`, `resolve_account`, the presets and the record codec of
    `ProviderAccount`, `default_account_for`, `local_gh::{github_hostname_of, local_gh_git_identity}`, with their errors. They do
    no I/O, but choosing the account is a decision, so 34b settles item by item what is a library and what is a port;
  - `impl ProviderAccountsPort for AccountsServiceImpl<S>` in `tddy-daemon-rpc/src/families.rs` (58) goes to the wiring;
  - P279 needs little: `github_hostname_of` in `svc_trunk_watch_wiring.rs`, and paths of the api.
- **A contract under the api, not a double in each crate.** Eleven suites of three crates need the same open vault. A double
  in each would be three copies of `list` and `use_open`. `tddy-git` has the same three packages.
- **A shared suite for both implementers.** It is what keeps the double honest, since the suites that change stop
  reading a sealed file.
- **Suites about unlocking keep the real vault.** Their value is the passphrase, the key derivation and the throttle together.
- **`record_github_rejection` joins the port**, and is not a second trait: `github_rejection` is there, and one without the
  other cannot be used.
- **Self-review of the contract (2026-12-31):** commit 2 deletes three files. Every file a grep for `tddy_credentials` finds
  in the three crates has a line in steps 3 and 4. Not proven until `/green` compiles: that no suite calls a method on which
  the double panics, and that no wiring part misses a dependency of a moved suite.

## TODO

- [ ] Rebase onto `master`; repeat the greps of steps 3 and 4.
- [ ] Contract, api, the new method; testing package and its suite.
- [ ] `tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc`, then the wiring.
- [ ] Suites moved.
- [ ] `lines.py`; numbers corrected here.
- [ ] Manifests, acceptance labels, docs; guard green with the three rows gone.
