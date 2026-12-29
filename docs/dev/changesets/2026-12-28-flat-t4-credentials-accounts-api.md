# 2026-12-28 — The credential vaults behind ports, and tddy-accounts/api

**Type:** Refactor

`#flat-t4` 10 (PR #1549) cuts eight deep-to-deep edges from the flat-dependency allowlist without a
behaviour change: `P1` (`tddy-accounts` → `tddy-credentials`), `P101` (`tddy-daemon-auth` →
`tddy-credentials`), `P105` (`tddy-daemon-kernel` → `tddy-accounts`), `P178` (`tddy-github` →
`tddy-credentials`), `P188` (`tddy-host-service` → `tddy-accounts`), `P235` (`tddy-screen-sharing` →
`tddy-credentials`), `T4` (`tddy-daemon-auth` → `tddy-accounts`) and `T25` (`tddy-screen-sharing` →
`tddy-credential-sync`). The allowlist files for all eight are deleted; `LOCKED_ROWS` in
`tools/flat-dependencies/guard_test.py` is the frozen lock and is not edited.

- `tddy-credentials/api` holds the port traits `CredentialVaults`, `CredentialVault` and `UnlockGate`,
  the paired value `CredentialVaultPorts`, and `MIN_PASSPHRASE_CHARS`. `SessionVaults`, `SessionVault`
  and `UnlockThrottle` keep state, seal files and derive keys, so they stay in `tddy-credentials` and
  implement the ports there. The `UnlockGate::turn` future is boxed by hand, so no `async-trait` is
  added to the api.
- A new `tddy-accounts/api` holds the vault-prompt vocabulary (`VaultOperation`, `VaultPromptAbout`,
  `VaultPassphraseRequest`, `VaultPassphraseAsker`, `VaultPrompting`, `VaultRefusal` and its reasons).
  `settle_vault` stays in the deep `tddy-accounts` module and takes `&dyn CredentialVaults` /
  `&dyn UnlockGate`.
- `tddy-github` takes one `Option<CredentialVaultPorts>` instead of separate vault and throttle
  fields; `with_unlock_throttle` is gone. `tddy-screen-sharing` takes `Arc<dyn CredentialVaults>`.
- `tddy-daemon-auth` builds no vaults. `credential_vault_storage(fs, config)` (in `vault_lifetimes`)
  resolves `CredentialVaultStorage { dir, lifetimes }`: it probes `auth_storage`, warns on a loose
  directory, logs the lifetimes, and returns `None` with no `github:` block, no `auth_storage` or no
  provider. `build_auth_entries_admitting` now takes `Option<CredentialVaultPorts>`;
  `build_auth_entries` and `build_auth_entries_with` keep their signatures, probe through
  `credential_vault_storage`, and build no vaults. `AuthBuildResult` no longer carries
  `credential_vaults` or `unlock_throttle`, this crate no longer re-exports `SessionVaults` /
  `UnlockThrottle`, and `spawn_credential_sweep` is generic over `CredentialVaults`.
  `retained_github_token` takes `Option<&dyn CredentialVaults>`.
- The wiring builds the vaults: `tddy-daemon`'s `runtime/identity.rs` calls
  `credential_vault_storage`, builds one `SessionVaults` with the resolved lifetimes and one
  `UnlockThrottle`, and passes both as `CredentialVaultPorts` to `build_auth_entries_admitting` and
  on to the session host.
- Suites that need a real vault, real accounts, the real sync engine or the real throttle live in
  tests-only wiring parts: `tddy-accounts/whole/wiring-tests`, `tddy-github/whole/wiring-tests`,
  `tddy-screen-sharing/whole/wiring-tests`, and — joining the room-token suites already there from
  #1546 — the eight credential-vault suites and `tests/support` in
  `tddy-daemon-auth/whole/wiring-tests`.

Durable reference:
[`tddy-daemon-auth` auth service](../../../packages/tddy-daemon-auth/docs/auth-service.md),
[`tddy-credentials` credential store](../../../packages/tddy-credentials/docs/credential-store.md),
[flat dependencies](../guides/flat-dependencies.md).
