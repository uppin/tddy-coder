# flat-t4 n34c: agent launch reads vaults through the vault port (#flat-t4 34c)

**Type**: Refactor
**Complexity**: 2/5
**Snapshot mode:** full

## Responsibility

- `tddy-agent-launch` stops naming `tddy-accounts`, tests included.
- Reading an owner's records and stamping an identity on one become functions over the `CredentialVaults` port, in the library
  part that node 34b adds. The accounts service uses the same functions.
- Asking the owner of a locked vault for the passphrase stays in `tddy-accounts`, behind a new port, `VaultGate`, that the
  daemon installs.
- No behaviour changes in a daemon.

## Rows cut

| Row | From | To |
|---|---|---|
| P7 | `tddy-agent-launch` | `tddy-accounts` |

## How large it is

By grep on `5cff3c985`:

- `CredentialVaults` stays the type of `with_credential_vaults`, `LaunchSessions.vaults` and `SessionAccountAccess`, so **none of
  the 142 files that call `DaemonSessionHost::new` changes**, nor the 24 that build a `SessionAccountAccess`.
- `with_unlock_throttle` has one caller, `tddy-daemon/src/runtime/mount_host.rs`. No suite calls it.
- `SessionVaultSettle::new`: one call in production (`install_session_vault_settle`), five in wiring suites.
- `settle_the_start_vault(StartVault { .. })`: one call in production, two in wiring suites.
- In agent launch: five production files and three files of unit tests.
- **A compile-only implementer can do it, plus one new test to run locally.** The compiler finds every site but one: a host that
  is given no gate asks nobody, as a host without a throttle does today. The new test in `tddy-daemon` covers that site. CI
  runs the vault suites, which prove the rest.

## Boundaries

- Classes touched: `tddy-accounts`, `tddy-agent-launch`, `tddy-session-lifecycle` (deep modules); `//packages/tddy-accounts/api:api`
  (interface); `tddy-accounts/records` (library, from 34b); `tddy-daemon` (wiring); the tests-only wiring parts of
  `tddy-session-lifecycle` and `tddy-daemon-rpc`.
- No new package, no external crate new to the workspace.
- New edges: `tddy-agent-launch` -> `//packages/tddy-accounts/api:api`; `tddy-accounts/records` -> the crate `log`. The edge of
  agent launch to the records comes with 34b.
- It adds no edge from a deep module to the implementation of another, and no allowlist row.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto.
- Size (`lines.py`, production / tests; "after" is an estimate on top of 34b):

| Package | Now | After, about |
|---|---|---|
| `tddy-accounts` | 2,284 / 3,056 | 1,480 / 2,000 |
| `tddy-accounts/records` | 34b: 750 / 1,060 | 860 / 1,120 |
| `tddy-accounts:api` | 103 / 0 | 118 / 0 |
| `tddy-agent-launch` | 36,164 / 18,940 (over the limit) | 36,150 / 18,940 |
| `tddy-session-lifecycle` | 20,507 / 39,308 (over the limit) | the same |

  Treatment of the packages over the limit: none. They get no longer; splitting them is not this node's work.

## Placement

**Streak:** `#flat-t4`, node 34c
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/accounts-launch-ports`
**Why standalone:** it needs 34b, and waits for it on `master` instead of stacking on a plan.

## Dependencies

**Needs 34b** (`feature/flat-t4/accounts-ports`): the library part, and agent launch's pure uses moved to it. Expected overlap:

| PR | Files |
|---|---|
| #1651 (n43, in progress) | `launch_ports.rs`; `handler_state.rs`, `svc_host_groups.rs`; `runtime/mount_host.rs`; `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch`; `Cargo.lock` |
| #1655 (n37b, planned) | the same four sources |
| n47b (planned) | `BUILD.bazel` and `Cargo.toml` of `tddy-agent-launch` |

It is best landed after #1651, which is the larger one. This PR replaces lines there and adds none.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P7.json` is deleted. `guard_test` was run and fails on exactly that edge.
- No stubs are pushed.

## Green wave

After 34b, and by choice after #1651. One lane.

## Plan

### 1. Reads and the stamp, in `tddy-accounts/records`

New module `vault_records`. The bodies are those of `SessionVaultAccountStore` in `vault_store.rs`, with the subject in place of the
session token:

```rust
/// `subject`'s vault, open on this daemon, or why it cannot be read.
pub fn open_vault_of(vaults: &dyn CredentialVaults, subject: &str) -> Result<Arc<dyn CredentialVault>, AccountsError>;
/// Every record it holds, in the store's own order.
pub fn records_of(vaults: &dyn CredentialVaults, subject: &str) -> Result<Vec<CredentialRecord>, AccountsError>;
/// Stamp the identity derived from the record's own token onto it; mints no record.
pub fn stamp_account_identity(vaults: &dyn CredentialVaults, subject: &str, provider: &ProviderId, account: &AccountId,
    identity: &LinkedIdentity, stamped_at: u64) -> Result<(), AccountsError>;
```

- Move with them, as they are: `AccountsError` (`store.rs`), `refusal_of` and `refusal_for_closed` (`vault_store.rs`),
  `stamped_record` (`linking.rs`). `refusal_of` keeps its log target, `tddy_accounts`.
- `stamped_at` is an argument, because a library reads no clock.
- `SessionVaultAccountStore` keeps `AccountStore`, its provider-account traits and its lock. `vault_for`, `list` and
  `stamp_account_identity` resolve the token and call the functions above.
- The rest of `tddy-accounts`, and `tddy-daemon` (`account_linking.rs`, `coder_credential_source.rs`, `runtime/mount_accounts.rs`),
  name `AccountsError` and `refusal_of` from the records.

### 2. `VaultGate`, in `tddy-accounts/api/vault_gate.rs`

```rust
/// What lets an operation that reads `subject`'s vault on this daemon through.
#[async_trait]
pub trait VaultGate: Send + Sync {
    async fn settle(&self, subject: &str, prompting: VaultPrompting<'_>) -> Result<(), VaultRefusal>;
}
```

- `tddy-accounts/src/vault_gate.rs`: `DaemonVaultGate { vaults: Arc<dyn CredentialVaults>, throttle: Arc<dyn UnlockGate>,
  daemon_label: String }` implements it with one call of `settle_vault`, which stays public for its own suites.

### 3. `tddy-agent-launch`

| File | Becomes |
|---|---|
| `session_acting_identity.rs` | `vault_store()` becomes `vault_subject() -> Result<(&dyn CredentialVaults, String), SessionIdentityRefusal>`: no vaults, no sign-in and `NoSuchSession` are refused in today's order. `held_accounts` calls `records_of`; `derived_identity` calls `stamp_account_identity` with the time |
| `session_provider_route.rs`, `provider_account_lookup.rs` | `AccountsError` from the records |
| `session_vault_settle.rs` | `SessionVaultSettle::new(gate: Arc<dyn VaultGate>, asker: Option<Arc<dyn VaultPassphraseAsker>>)`; its two `settle_vault` calls become `gate.settle` |
| `start_vault_unlock.rs` | `StartVault` goes; `settle_the_start_vault(gate: &dyn VaultGate, ..)` |
| `launch_ports.rs` | `unlock_throttle` and `daemon_label` go, `vault_gate: Option<Arc<dyn VaultGate>>` comes; `vaults` stays |

Unit tests: `session_acting_identity_tests` removes a record through `InMemoryVaults::use_open(..)` in place of the store;
`provider_account_lookup_tests` and `session_acting_identity_tests` take `AccountsError` from the records.

### 4. Injection

| Where | Becomes |
|---|---|
| `svc_host_groups.rs`, `svc_host_builders/svc_credential_builders.rs` | `installs.vault_gate`, `with_vault_gate(Arc<dyn VaultGate>)` in place of `unlock_throttle`, `with_unlock_throttle` |
| `handler_state.rs` | passes `vault_gate` on; the `daemon_label` line goes |
| `svc_session_vault_settle_wiring.rs` | installs `SessionVaultSettle::new(gate, asker)` when there is a gate |
| `tddy-daemon/src/runtime/mount_host.rs` | when the daemon has vaults: `.with_vault_gate(Arc::new(DaemonVaultGate::new(vaults, unlock_throttle, label)))`, the label from `local_base_instance_id_for_config`, which both uses take it from today |

The throttle is still the one `UnlockVault` is gated through: the same `Arc` goes to the auth entries and into the gate. A host
without vaults has no gate, settles nothing, and its reads refuse with `NoVaultsConfigured`, as today.

### 5. Suites

- No suite moves. The wiring suites build `DaemonVaultGate` from the vaults, throttle and label they hold:
  `tddy-daemon-rpc/whole/wiring-tests/tests/work_item_git_tools_acceptance.rs`; in `tddy-session-lifecycle/whole/wiring-tests/tests`:
  `background_vault_reads_never_prompt_acceptance`, `session_github_token_vault_unlock_acceptance`,
  `peer_vault_unlock_end_to_end_acceptance`, `resume_vault_unlock_acceptance`, `start_vault_unlock_acceptance`.
- The suites of `tddy-accounts` change imports. `vault_store_acceptance` keeps proving the read and the stamp over a sealed vault.
- New in `tddy-accounts/records/tests`, over `InMemoryVaults`: a locked and an uninitialized vault are refused, never listed
  as empty; a stamp on a record that is not there is `NotFound`.
- New in `tddy-daemon`: a daemon that keeps vaults has a session host with a gate.

### 6. Manifests and docs

- `BUILD.bazel` of `tddy-agent-launch` loses `//packages/tddy-accounts` and gets its `:api`. `Cargo.toml` keeps it with a comment.
- `packages/tddy-agent-launch/docs/module-layout.md`: the vault paragraphs. `packages/tddy-accounts/docs/`: the gate and the reads.
- For `/green`: `//tools/flat-dependencies:all`, the unit tests of `tddy-agent-launch`, the suites of `tddy-accounts` and its
  records, the new test of `tddy-daemon`; every test target of the callers built.

## Decisions

- **Functions over the vault port, not a second port.** A port `OwnerVaults` with a double was the first design. It changes the type
  of `with_credential_vaults` in nine suites and 24 builders of `SessionAccountAccess`, and its double would repeat the
  read rules. `CredentialVaults` is a port already, with an in-memory double.
- **They may be a library.** They keep nothing and reach a vault only through the port they are handed, as
  `tddy-actions/tools` reaches files. The risk: a strict reader calls the stamp a decision. It has none: the caller names the
  record and the identity.
- **The gate is a port, not a library.** `settle_vault` decides how often to ask and what a wrong answer costs. That is the
  accounts module's rule, with one throttle behind it.
- **The gate holds the label and the throttle.** Three values that always came together become one, and a caller cannot pair a
  vault with a second throttle.
- **`Option`, silent when absent, as today.** A refusal would change what a daemon without vaults does. The new test guards the one
  production site.
- **Self-review of the contract (2026-12-31):** commit 2 deletes one file. Every use of `tddy_accounts` in agent launch, by grep,
  is a moved value of 34b or has a line in step 3. Not proven until `/green` compiles it: that `Send` futures hold with
  `&dyn VaultGate` across the start's await points.

## TODO

- [ ] After 34b: rebase, repeat the greps.
- [ ] `vault_records`, `VaultGate`, `DaemonVaultGate`.
- [ ] Agent launch; injection; wiring suites; the new tests.
- [ ] `lines.py`; numbers corrected here. Manifests, docs; guard green with P7 gone.
