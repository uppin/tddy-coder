# flat-t4 10: the credential vaults behind ports, and tddy-accounts/api (#flat-t4 10)

**Type**: Refactor
**Complexity**: 5/5 (8 rows, 9 crates touched, 3 new test parts and 1 shared one, 1 new api)

## Responsibility

`tddy-credentials`' deep types `SessionVaults`, `SessionVault` and `UnlockThrottle` keep state, seal files and derive keys
(Argon2). They stay in the crate. Three **port traits** (`CredentialVaults`, `CredentialVault`, `UnlockGate`) and one
value (`CredentialVaultPorts`) go into `tddy-credentials/api`. The crate implements them for its own types, and the four
callers take `dyn` ports. `tddy-daemon`, the wiring, builds the vaults and the throttle. `tddy-daemon-auth` no longer
builds them: it keeps only its decisions (the probe, the lifetimes, the log lines), as `credential_vault_storage`. The
vault-prompt vocabulary of `tddy-accounts` (types, a port trait, the refusal value and its `Status`) moves to a new
`tddy-accounts/api`. `settle_vault`, which does the work, stays in the deep module. No secret value moves or is printed.
Tests that need a real vault, real accounts or the real sync engine move to `whole/wiring-tests` parts, unchanged except
for the `use` paths and the constructor lines named below.

## Rows cut

Cut here: P1 tddy-accounts→tddy-credentials · P105 tddy-daemon-kernel→tddy-accounts ·
P178 tddy-github→tddy-credentials · P188 tddy-host-service→tddy-accounts · P235 tddy-screen-sharing→tddy-credentials ·
T25 tddy-screen-sharing→tddy-credential-sync. Deferred with step D: P101 tddy-daemon-auth→tddy-credentials and
T4 tddy-daemon-auth→tddy-accounts (their allowlist rows stay until D lands).

## Boundaries

- Out of scope: P11 (agent-launch), P129 (daemon-rpc), P287 (session-lifecycle), and P7/P121/P279 (→accounts). These
  crates keep the concrete types. They change only at the call sites listed in step E, where a concrete `Arc` must
  become a `dyn` port.
- `tddy-github`'s other rows belong to GH1. `build_auth_entries` and `build_auth_entries_with` keep their signatures.
- Lines (lines.py, production/tests): credentials 1449/1847 (+~120 prod), credentials:api 343/31 (+~90), accounts
  2364/3839 (−~140 prod, −~900 tests), daemon-auth 1526/5038 (−~3000 tests), screen-sharing 2896/2410 (−~1700 tests).
  Every package stays far below 10,000. No treatment is needed.

## Dependencies

- **LK1 #1546** creates `packages/tddy-daemon-auth/whole/wiring-tests` (its plan §D2) and moves `token_service_acceptance`,
  `cross_crate_session_token_acceptance` and the mint tests of `src/auth.rs` there. Step D adds to **that same part**.
  Run step D after #1546 lands, rebased on master. Both PRs edit `src/auth.rs`'s `mod tests`; the second to land merges
  the two lists of moved tests. If #1546 has not landed when [G] reaches step D, stop and ask the orchestrator.
  **Status (2026-12-29):** #1546 is still open and `packages/tddy-daemon-auth/whole/wiring-tests` exists on neither
  master nor this branch, so step D (D1–D7) and the identity wiring E2 that builds on D3 are deferred. This branch
  cuts the other six rows; daemon-auth only adapts to the new `CredentialVaultPorts` signature of `tddy-github`.
  D lands as a follow-up on top of #1546, deleting P101 and T4 then.

## Plan

Signatures are quoted from master d9d2da8b9. "→" means replaced by.

**A. `tddy-credentials/api`: the ports (no behaviour)**
A1. New `api/ports.rs`, declared as `mod ports;` in `api/mod.rs` and exported beside the existing exports (mod.rs:17–22)
by `pub use ports::{CredentialVault, CredentialVaultPorts, CredentialVaults, UnlockGate, UnlockTurn};`. It imports only
`std` and `super::*` items.
- `pub trait CredentialVault: Send + Sync`. It replaces `SessionVault` (src/vault.rs:205) for callers:
  `fn put(&self, record: CredentialRecord) -> Result<(), VaultError>` (vault.rs:224);
  `fn get(&self, provider: &ProviderId, account: &AccountId) -> Result<Option<CredentialRecord>, VaultError>` (vault.rs:240);
  `fn list(&self, provider: Option<&ProviderId>) -> Result<Vec<CredentialRecord>, VaultError>` (vault.rs:262);
  `fn remove(&self, provider: &ProviderId, account: &AccountId) -> Result<(), VaultError>` (vault.rs:284).
- `pub trait CredentialVaults: Send + Sync`. It replaces `SessionVaults` (src/sessions.rs:49) for callers. Each method
  is copied from the `pub fn` at the line given: `state(&self, subject: &str) -> VaultState` (sessions.rs:174);
  `use_open(&self, subject: &str) -> Option<Arc<dyn CredentialVault>>` (:436, which returns `Option<Arc<SessionVault>>`);
  `holds_pending(&self, subject: &str) -> bool` (:202); `discard_pending(&self, subject: &str)` (:212);
  `github_rejection(&self, subject: &str) -> Option<String>` (:196);
  `retain(&self, subject: &str, record: CredentialRecord) -> Result<Retained, VaultError>` (:223);
  `sign_in_without_credential(&self, subject: &str) -> Result<Retained, VaultError>` (:257);
  `unlock(&self, subject: &str, passphrase: &SecretString) -> Result<UnlockKey, VaultError>` (:280);
  `create(&self, subject: &str, passphrase: &SecretString) -> Result<UnlockKey, VaultError>` (:302);
  `reset(&self, subject: &str, new_passphrase: &SecretString) -> Result<Reset, VaultError>` (:325);
  `reopen(&self, unlock: &UnlockKey) -> Result<UnlockKey, VaultError>` (:356);
  `forget(&self, unlock: &UnlockKey) -> Result<(), VaultError>` (:407);
  `open_from_prompt(&self, subject: &str, passphrase: &SecretString) -> Result<(), VaultError>` (src/sessions/prompt_open.rs:16);
  `pending_lifetime(&self) -> Option<Duration>` (:149); `idle_lifetime(&self) -> Option<Duration>` (:137);
  `expire_pending(&self) -> usize` (:156); `evict_idle(&self) -> usize` (:143).
- `pub type UnlockTurn<'a> = Box<dyn Send + 'a>;` and `pub trait UnlockGate: Send + Sync`. It replaces `UnlockThrottle`
  (src/unlock_throttle.rs:30):
  `fn turn(&self) -> Pin<Box<dyn Future<Output = Result<UnlockTurn<'_>, ThrottleStopped>> + Send + '_>>` replaces
  `pub async fn turn(&self) -> Result<SemaphorePermit<'_>, ThrottleStopped>` (:46). The future is boxed by hand, so the
  api needs no `async-trait`.
  `fn allow(&self, login: &str) -> Result<(), Throttled>` (:55).
  `fn record_outcome(&self, login: &str, outcome: Result<(), &VaultError>)` replaces the generic
  `pub fn record<T>(&self, login: &str, outcome: &Result<T, VaultError>)` (:64), which a `dyn` trait cannot hold.
  Callers write `outcome.as_ref().map(|_| ())`.
- `#[derive(Clone)] pub struct CredentialVaultPorts { pub vaults: Arc<dyn CredentialVaults>, pub unlock_throttle: Arc<dyn UnlockGate> }`.
  This is the pair an `auth.AuthService` needs, so neither half can be wired without the other.
A2. `MIN_PASSPHRASE_CHARS` (src/vault.rs:91, `pub const MIN_PASSPHRASE_CHARS: usize = 8;`, with its doc) moves to
`api/vault.rs` and is added to mod.rs:22's `pub use vault::{…}`. No code in src/ uses it (only github does), so
src/vault.rs just loses it. src/lib.rs:51–53 exports it from `api` (the path `tddy_credentials::MIN_PASSPHRASE_CHARS` is kept).
A3. New `src/ports.rs` (`mod ports;` in lib.rs) holds `impl CredentialVaults for SessionVaults`,
`impl CredentialVault for SessionVault` and `impl UnlockGate for UnlockThrottle`. Each method calls the inherent method
by path, e.g. `SessionVaults::state(self, subject)`. `use_open` maps with `|v| v as Arc<dyn CredentialVault>`. `turn` is
`Box::pin(async move { UnlockThrottle::turn(self).await.map(|p| Box::new(p) as UnlockTurn<'_>) })`. `record_outcome`
matches as `record` does (Ok → `record(login, &Ok::<(), VaultError>(()))`, Err(e) → `record(login, &Err::<(), _>(e.clone()))`).
src/lib.rs's `pub use api::{…}` adds the five new names.

**B. `tddy-accounts/api` (new) and the accounts cut (P1, P105, P188)**
B1. Create `packages/tddy-accounts/api/` like `packages/tddy-ssh-key/api`. Its BUILD.bazel is
`tddy_rust_api(crate_name = "tddy_accounts", proc_macro_crates = ["async-trait"], deps = ["//packages/tddy-rpc", "//packages/tddy-ssh-key/api:api"])`.
`lib.rs` is `#[path = "mod.rs"] pub mod api;`. `mod.rs` holds `mod vault_gate; pub use vault_gate::{…}`, and
`api/vault_gate.rs` gets src/vault_gate.rs:19–151 verbatim: `MAX_VAULT_PASSPHRASE_TRIES` (:20), `VaultOperation` (:24),
`VaultPromptAbout` (:39), `VaultPassphraseRequest<'a>` (:47), `#[async_trait] pub trait VaultPassphraseAsker` (:61),
`VaultPrompting<'a>` (:66), `VaultRefusalReason` (:81), `VaultRefusal` + `status()` (:100–146), and the private
`whole_seconds` (:149). Their imports `tddy_rpc::{Code, Status}` and `tddy_ssh_key_api::api::{AskpassOutcome, PromptWait}`
are reachable today, as vault_gate.rs:16–17 shows. Add `"tddy-accounts/api"` to the root BUILD.bazel package list (next
to `"tddy-credentials/api"`, :302), and `has_api = True` to packages/tddy-accounts/BUILD.bazel.
B2. src/vault_gate.rs keeps `settle_vault` and `try_open_from`, and starts with
`pub use tddy_accounts_api::api::{MAX_VAULT_PASSPHRASE_TRIES, VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout, VaultPrompting, VaultRefusal, VaultRefusalReason};`.
That keeps `tddy_accounts::vault_gate::X` working for P279. src/lib.rs adds `pub use tddy_accounts_api::api;` and keeps
its re-export list (lib.rs:56–59) unchanged.
B3. Signatures: `settle_vault(vaults: &SessionVaults, throttle: &UnlockThrottle, …)` (vault_gate.rs:156–158) →
`vaults: &dyn CredentialVaults, throttle: &dyn UnlockGate`. `try_open_from(vaults: &SessionVaults, …)` (:225–226) →
`&dyn CredentialVaults`. `throttle.record(subject, &outcome)` (:205) → `throttle.record_outcome(subject, outcome.as_ref().map(|_| ()))`.
`SessionVaultAccountStore { vaults: Arc<SessionVaults> }` and `::new(vaults: Arc<SessionVaults>, …)` (vault_store.rs:27, :37) →
`Arc<dyn CredentialVaults>`. `vault_for(..) -> Result<(String, Arc<SessionVault>), _>` (:79) → `Arc<dyn CredentialVault>`.
`CoderAccounts { vaults }` and `::new(vaults: Arc<SessionVaults>, …)` (coder_account.rs:216, :226) →
`Arc<dyn CredentialVaults>`. `open_vault(..) -> Result<Arc<SessionVault>, _>` (:307) → `Arc<dyn CredentialVault>`.
`pub(crate) fn refusal_of` (vault_store.rs:164) becomes `pub` and is re-exported from lib.rs, because the moved tests (B5)
call it.
B4. Every `use tddy_credentials::{…}` in tddy-accounts src/ and tests/ → `use tddy_credentials_api::api::{…}`. All
names are exported at mod.rs:17–22 or :29/:55 (`ProviderId`, `AccountId`), or by A1/A2. BUILD.bazel deps:
`//packages/tddy-credentials` → `//packages/tddy-credentials/api:api`. Cargo.toml drops `tddy-credentials` and gets a
comment like the existing one for the ssh-key api. Cargo.lock: drop `"tddy-credentials"` from tddy-accounts' list.
B5. New part `packages/tddy-accounts/whole/wiring-tests` (package `tddy-accounts-whole-wiring-tests`, class
`wiring_tests_only`). It is built like packages/tddy-host-roster/whole/wiring-tests/BUILD.bazel, `testonly`,
`lib = False`, with dev_deps tddy-accounts, tddy-credentials, tddy-fs-testing, tddy-rpc, tddy-service-interface and
`//packages/tddy-ssh-key/api:api`. Register it in the root Cargo.toml members, the root BUILD.bazel cargo-files group
and package list, and crates.json. Move into it: `tests/coder_account_acceptance.rs` (whole);
`tests/vault_store_acceptance.rs`, which takes the in-crate tests of vault_store.rs:300–800 that reach `a_daemon_over`,
`ada_created_her_vault_holding`, `ada_unlocked_her_vault_holding`, `CredentialStore` or `SessionVaults`, with those
helpers and `accounts_in`/`a_credential`/`a_provider_account`/`a_meta_account` (`crate::` → `tddy_accounts::`);
`tests/vault_gate_acceptance.rs`, which takes vault_gate.rs:236–318. The tests that reach none of those
(`a_locked_vault_stays_locked`, `an_io_failure_…`, `a_failure_meant_for_the_person_…`) stay in-crate. Where a moved
test passes `Arc::clone(&vaults)` to a `dyn` parameter, write `Arc::clone(&vaults) as Arc<dyn CredentialVaults>`.
B6. daemon-kernel session_notification.rs:195 `pub use tddy_accounts::VaultOperation;` →
`pub use tddy_accounts_api::api::VaultOperation;`. host-service about.rs:8, host_prompt_stream.rs:254 and
askpass/vault_passphrase.rs:4 change `tddy_accounts::` → `tddy_accounts_api::api::`. In both BUILD.bazel files,
`//packages/tddy-accounts` → `//packages/tddy-accounts/api:api`. Drop the Cargo.toml lines (daemon-kernel :16,
host-service :68) and their Cargo.lock entries.

**C. github (P178)**
C1. auth_service.rs:60 `credential_vaults: Option<Arc<SessionVaults>>` and :69 `unlock_throttle: Arc<UnlockThrottle>` →
one field `credential_vaults: Option<CredentialVaultPorts>`. Delete :98 and :117 (`Arc::new(UnlockThrottle::default())`).
`with_credential_vaults(self, vaults: Arc<SessionVaults>)` (:125) → `with_credential_vaults(self, ports: CredentialVaultPorts)`.
Delete `with_unlock_throttle` (:134). :24 `pub use tddy_credentials::FREE_WRONG_PASSPHRASES;` →
`pub use tddy_credentials_api::api::FREE_WRONG_PASSPHRASES;` (mod.rs:21).
C2. auth_service/vault.rs: imports :8–12 → `tddy_credentials_api::api::{…, CredentialVaults, MIN_PASSPHRASE_CHARS}`.
`vaults(&self) -> Option<&SessionVaults>` (:58) → `Option<&dyn CredentialVaults>` (`.as_ref().map(|p| &*p.vaults)`).
`reopen_with_the_presented_key(.., vaults: &SessionVaults, ..)` (:155) and `open_without_passphrase(&self, vaults: &SessionVaults, ..)`
(:199) → `&dyn CredentialVaults`. `vaults_to_unlock(&self) -> Result<Arc<SessionVaults>, Status>` (:260) →
`Result<CredentialVaultPorts, Status>`. In UnlockVault/ResetVault (:282–334), `self.unlock_throttle` → the ports'
`unlock_throttle`, and :304 → `record_outcome(&login, opened.as_ref().map(|_| ()))`. :357 → `self.credential_vaults.as_ref().map(|p| &p.vaults)`.
C3. BUILD.bazel deps `//packages/tddy-credentials` → `//packages/tddy-credentials/api:api`. Drop Cargo.toml :24 and its
Cargo.lock entry.
C4. New part `packages/tddy-github/whole/wiring-tests` (registered as in B5). Move
`tests/github_credential_rejection_status_acceptance.rs` and `tests/github_token_retention_acceptance.rs`, with the
dev_deps their imports name plus tddy-credentials. `.with_credential_vaults(Arc::clone(&vaults))` →
`.with_credential_vaults(CredentialVaultPorts { vaults: Arc::clone(&vaults) as Arc<dyn CredentialVaults>, unlock_throttle: Arc::new(UnlockThrottle::default()) })`.

**D. daemon-auth (P101, T4)**. Run this after #1546.
D1. New in vault_lifetimes.rs: `pub struct CredentialVaultStorage { pub dir: PathBuf, pub lifetimes: VaultLifetimes }` and
`pub fn credential_vault_storage(fs: &dyn tddy_fs_contract::Fs, config: &DaemonConfig) -> anyhow::Result<Option<CredentialVaultStorage>>`.
It replaces `probed_credential_vaults_on(fs, config, lifetimes) -> anyhow::Result<Option<Arc<SessionVaults>>>`
(auth/entry_parts.rs:69–96) and the log half of `credential_vaults_in(dir, lifetimes, fs) -> SessionVaults`
(vault_lifetimes.rs:94–130). Order, as today (auth.rs:192–212): `None` when `config.github` is `None`; else
`VaultLifetimes::of(github)?`; when `auth_storage` is `Some`, `probe_writable_on` + the posture warning (entry_parts.rs:75–85)
and the lifetime `info`/`warn` lines (vault_lifetimes.rs:99–126); then `None` when `github_provider_kind(github)` is
`None` (the "no provider" path, auth.rs:228); else `Some`. Delete `credential_vaults_in` and `probed_credential_vaults_on`.
Export both new names from lib.rs.
D2. `spawn_credential_sweep(vaults: &Arc<SessionVaults>)` (vault_lifetimes.rs:149) →
`spawn_credential_sweep<V: CredentialVaults + ?Sized + 'static>(vaults: &Arc<V>)`. `sweep(vaults: Weak<SessionVaults>, ..)`
(:158) → `Weak<V>` with the same bound. Its callers do not change.
D3. `build_auth_entries_admitting(config, web, tokens, admission, fs: Arc<dyn Fs>)` (auth.rs:183–189) →
`…, admission, vaults: Option<CredentialVaultPorts>)`. Its body drops :197 (`VaultLifetimes::of`, now in D1), :212
(`probed_credential_vaults_on`) and :219, keeps the dev_vault check (:198), and passes `vaults` to `provider_auth_entry`. `build_auth_entries_with`
(auth.rs:162, unchanged signature) runs `credential_vault_storage(&*fs, config)?;`, so its probe stays, and then calls
admitting with `None`. `build_auth_entries` (:137) is unchanged. Both now build no vaults. Their doc says so and names
`build_auth_entries_admitting` and the daemon's wiring.
D4. `AuthBuildResult` (auth.rs:34): delete `credential_vaults` (:40) and `unlock_throttle` (:44), and the same two
lines in `without_sign_in` (:122–123). `provider_auth_entry(.., credential_vaults: Option<Arc<SessionVaults>>, unlock_throttle: Arc<UnlockThrottle>, ..)`
(entry_parts.rs:18–25) and `auth_service_entry(.., credential_vaults, unlock_throttle, ..)` (auth.rs:518–525) →
one `vaults: Option<CredentialVaultPorts>`. Drop `.with_unlock_throttle(..)` (:531). :541–542 →
`Some(ports) => service.with_credential_vaults(ports)`.
D5. `retained_github_token(vaults: Option<&tddy_credentials::SessionVaults>, ..)` (github_pr_credentials.rs:61–62) →
`Option<&dyn CredentialVaults>`, with :65's import from `tddy_credentials_api::api`. Delete lib.rs:76–86 (the
`SessionVaults`/`UnlockThrottle` re-exports and their docs). BUILD.bazel deps `//packages/tddy-credentials` →
`//packages/tddy-credentials/api:api`; drop dev_dep `//packages/tddy-accounts`. Drop the Cargo.toml entries
(`tddy-credentials`, dev `tddy-accounts`) and their Cargo.lock entries.
D6. In-crate tests. auth.rs:774 `keeps_credential_vaults_in_the_configured_auth_storage_once_it_probes_writable` calls
`credential_vault_storage(&tddy_fs_testing::DiskFs, &config)` and asserts `(storage.dir, probe file exists)`.
`refuses_to_start_…` (:799) is unchanged. tests/vault_lifetime_config_acceptance.rs:195–204 reads
`credential_vault_storage(..)?.lifetimes` in place of `.credential_vaults` and the vaults' `pending_lifetime()`/`idle_lifetime()`.
D7. Move into `packages/tddy-daemon-auth/whole/wiring-tests`: `tests/support/` and the eight suites that use it:
credential_vault_guard, dev_vault_without_passphrase, login_opens_the_credential_store, open_vault_idle_expiry,
pending_login_expiry, vault_backoff_shared (T4), vault_passphrase_from_this_machine, vault_unlock_across_restart.
Add dev_deps tddy-daemon-auth, tddy-credentials, tddy-accounts, tddy-github, tddy-daemon-kernel config, tddy-fs-testing,
`//packages/tddy-ssh-key/api:api`, and whatever else their imports name. In support/mod.rs, `running_with(&self, vaults)`
(:116) takes `throttle: Arc<tddy_credentials::UnlockThrottle>` and calls `.with_credential_vaults(CredentialVaultPorts { vaults: Arc::clone(&vaults) as Arc<dyn CredentialVaults>, unlock_throttle: throttle })`.
`running()` passes `Arc::new(UnlockThrottle::default())`. `running_sharing` (:105) passes its own throttle and drops
`.with_unlock_throttle`. `the_auth_service(config)` (:426) builds the way step E2 does: `load_signing_key` +
`SessionTokens::new(&key, Arc::new(StandaloneKeyDirectory))` (as auth.rs:143–144), `credential_vault_storage`, the
vaults and the throttle, then `build_auth_entries_admitting(config, ("127.0.0.1", 8080), &tokens, None, ports)`.
dev_vault_without_passphrase_acceptance.rs:138 builds the same way.

**E. Call sites outside the eight rows (signature fallout only)**
E1. `Arc::clone(x)` passed where a `dyn` port is now expected does not compile (the compiler says "expected
`&Arc<dyn …>`"). Write `Arc::clone(x) as Arc<dyn CredentialVaults>`. The sites: tddy-daemon account_linking.rs:271,
:276, host_roster_wiring.rs:76, coder_credential_source.rs:118 (`Arc::clone(&vaults)`); tddy-agent-launch
session_acting_identity.rs:423 and session_acting_identity_tests.rs:538. agent-launch session_vault_settle.rs:99 and
:126 pass `&self.vaults` and `&self.throttle` (`Arc<…>`, :34–35) → `&*self.vaults`, `&*self.throttle`.
E2. tddy-daemon runtime/identity.rs:80–111. Before `build_auth_entries_admitting`: `let fs: Arc<dyn tddy_fs_contract::Fs> = Arc::new(tddy_fs::DiskFs);`,
`let storage = tddy_daemon_auth::credential_vault_storage(&*fs, &keys.auth_config)?;`,
`let credential_vaults = storage.map(|s| Arc::new(tddy_credentials::SessionVaults::new(Arc::clone(&fs), s.dir).with_pending_lifetime(s.lifetimes.pending).with_idle_lifetime(s.lifetimes.idle)));`
(the builders are at sessions.rs:90/:113/:122), and `let unlock_throttle = Arc::new(tddy_credentials::UnlockThrottle::default());`.
The 5th argument becomes
`credential_vaults.as_ref().map(|v| CredentialVaultPorts { vaults: Arc::clone(v) as Arc<dyn CredentialVaults>, unlock_throttle: Arc::clone(&unlock_throttle) as Arc<dyn UnlockGate> })`.
:110–111 take the two locals.
E3. `tddy_daemon_auth::SessionVaults` / `::UnlockThrottle` → `tddy_credentials::…`, a path change only. tddy-daemon:
runtime.rs:288/:300, runtime/tasks.rs:88, runtime/identity.rs:5/:36, runtime/mount_accounts.rs:7, credential_sync.rs:28,
tests accounts_stub_daemon/orchestrator_target_start/provider_route_listing. session-lifecycle (which has the
`tddy-credentials` dep, P287): coding_agent_launcher.rs:84, svc_host_groups.rs:87/:91, svc_trunk_watch_wiring.rs:17,
handler_state.rs:109, svc_credential_builders.rs:9/:22.
E4. tddy-daemon mount_accounts.rs:54 `.with_credential_vaults(self.identity.credential_vaults.clone())` →
`.with_credential_vaults(self.identity.credential_vaults.clone().map(|v| v as Arc<dyn CredentialVaults>))`.

**F. screen-sharing (P235, T25)**
F1. `use tddy_credentials::…` → `tddy_credentials_api::api::…` in host_desktop_sign_in.rs:25, screen_sharing_records.rs:24,
screen_sharing_service.rs:21, session_vault_target_store.rs:11 and screen_sharing_service_tests.rs:404.
`RememberedDesktopCredentials { vaults }` / `::new(vaults: Arc<SessionVaults>)` (host_desktop_sign_in.rs:283/:288),
`ScreenSharingServiceImpl::with_credential_vaults(self, vaults: Option<Arc<SessionVaults>>)` (screen_sharing_service.rs:180),
`SessionVaultTargetStore { vaults }` / `::new(vaults: Arc<SessionVaults>, ..)` (session_vault_target_store.rs:30/:36) →
`Arc<dyn CredentialVaults>`. `vault_for` (:44) and `pub(crate) fn open_vault(vaults: &SessionVaults, ..) -> Result<Arc<SessionVault>, _>`
(:53–55) → `&dyn CredentialVaults` / `Arc<dyn CredentialVault>`. BUILD.bazel: deps → `//packages/tddy-credentials/api:api`;
drop dev_dep `//packages/tddy-credential-sync`. Drop the Cargo.toml and Cargo.lock entries.
F2. New part `packages/tddy-screen-sharing/whole/wiring-tests` (registered as in B5). Move `tests/common/` and
bridge_readiness, host_desktop_sign_in, ios_simulator_targets, x11_channels (the four that use `common`),
session_vault_target_store_acceptance, screen_sharing_record_propagation (T25), and `tampering_with_a_stored_targets_host_fails_the_open`
with its helper `tamper_with_the_first_sealed_record` (screen_sharing_records_unit.rs:204–254) as
`tests/screen_sharing_records_vault_acceptance.rs`. Bring their dev_deps (tddy-livekit, tddy-sandbox-fixtures,
tddy-testing-commons, tddy-fs-testing, tddy-credentials, tddy-credential-sync, tddy-screen-sharing, …) and the
`test_data` `//:workspace-cargo-files` if a moved test reads it. Tests left in the crate change only their `use` paths.

**G. Contract**: rows deleted in commit 2. Build in this order: A, B, C, F, E, then D after #1546.

## Verification

Per node-brief Gates: `scripts/bazel-run.sh test --disk_cache= //tools/flat-dependencies:all`. A `-Dwarnings` build of
every target of tddy-credentials (+api), tddy-accounts (+api, +whole/wiring-tests), tddy-daemon-kernel,
tddy-host-service, tddy-github (+whole/wiring-tests), tddy-daemon-auth (+whole/wiring-tests), tddy-screen-sharing
(+whole/wiring-tests), tddy-agent-launch, tddy-session-lifecycle and tddy-daemon, in batches of about 10, with an
expunge before the last three. The touched packages' structure tests. `bash scripts/run-ci-script-checks.sh`. rustfmt
`--check` on the changed .rs files.

## Decisions

- **Ports, not moved types.** `SessionVaults`, `SessionVault` and `UnlockThrottle` keep state, do file I/O and
  derive keys, so they cannot go into an api (lesson: behaviour goes behind a port). Moving `UnlockThrottle` into
  the api as a "value" was rejected because it holds a semaphore and a per-user backoff map.
- **The wiring builds the vaults.** `tddy-daemon` builds them (E2). `tddy-daemon-auth` keeps the probe and the lifetime
  rules (`credential_vault_storage`), which are its decisions. A factory port was rejected: it would add a trait whose
  only job is to call a constructor.
- **`build_auth_entries`/`_with` keep their signatures and build no vaults.** They have no production caller (only
  `_admitting` has: tddy-daemon identity.rs:80). About 30 test call sites in 5 crates, including LK1's moved suites,
  stay unchanged. `_with` keeps the `auth_storage` probe.
- **`CredentialVaultPorts` pairs vaults and throttle.** `AuthServiceImpl` no longer keeps "a throttle of its own".
  Every vault-backed `UnlockVault` uses the throttle the wiring gives it, and `with_unlock_throttle` is gone.
- **`refusal_of` becomes `pub`.** It maps a `VaultError` to an `AccountsError` with no secret, and the vault-store tests
  that moved need it.
- **`spawn_credential_sweep` is generic over `?Sized`.** This keeps tddy-daemon mount_host.rs:451 and the moved suites
  unchanged.
- No interim `tddy_core::` path is added (CZ gate). No new external crate is added. The api's `turn` future is boxed
  by hand, so no crate is added for it.
