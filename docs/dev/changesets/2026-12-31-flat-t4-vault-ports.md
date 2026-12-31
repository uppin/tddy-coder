# 2026-12-31 — Callers hold the credential vaults as ports

**Type:** Refactor (#1652, `#flat-t4` n34, first of two)

- `tddy-agent-launch`, `tddy-daemon-rpc` and `tddy-session-lifecycle` name `tddy-credentials:api` only,
  their tests included: they take `CredentialVaults` and `UnlockGate`. Rows P11, P129 and P287 are cut.
- `CredentialVaults` has one more method, `record_github_rejection`.
- New `tddy-credentials/contract` (the api's types, which the api re-exports) and
  `tddy-credentials/testing` (`InMemoryVaults` and the `contract_suite` both vaults run).
- The six suites about unlocking a vault are in `tddy-session-lifecycle/whole/wiring-tests` and keep the
  real one. The suites that only need a stored record use `InMemoryVaults`.
- No behaviour changes in a daemon.
- Lines (production / tests): `tddy-credentials` 1,552 / 1,882; `contract` 395 / 31; `testing` 371 / 35;
  `:api` 9 / 0; `tddy-agent-launch` 36,119 / 19,081; `tddy-daemon-rpc` 26,915 / 28,623;
  `tddy-session-lifecycle` 20,418 / 39,232; its `whole/wiring-tests` 0 / 5,727.

**Next (34b, `feature/flat-t4/accounts-ports`): P7, P121, P279**, the rows to `tddy-accounts`.

- Ports needed: listing and stamping a session's accounts
  (`SessionVaultAccountStore::{list, stamp_account_identity}`) and `settle_vault`, given to
  `SessionAccountAccess`, `SessionVaultSettle` and `StartVault`.
- To place, item by item as library or port: `acting_identity`, `acting_token`, `git_identity_of`,
  `resolve_account`, the presets and record codec of `ProviderAccount`, `default_account_for`,
  `local_gh::{github_hostname_of, local_gh_git_identity}`, with their errors.
- `impl ProviderAccountsPort for AccountsServiceImpl<S>` (`tddy-daemon-rpc/src/families.rs`) goes to the
  wiring.
- P279 needs `github_hostname_of` in `svc_trunk_watch_wiring.rs`, and paths of the api.
