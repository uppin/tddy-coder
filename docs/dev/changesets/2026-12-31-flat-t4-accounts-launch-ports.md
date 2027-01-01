# 2026-12-31 — Agent launch reads vaults through the vault port

**Type:** Refactor (#1661, `#flat-t4` n34c)

- `tddy-agent-launch` names `tddy-accounts:api` and `tddy-accounts/records` only. Row P7 is cut.
- The records part holds the reads of an owner's vault over `CredentialVaults` (`open_vault_of`,
  `records_of`, `stamp_account_identity`, `AccountsError`, `refusal_of`, `stamped_record`).
  `tddy-accounts` re-exports none of them.
- A new port, `VaultGate` (`tddy-accounts:api`), asks a locked vault's owner for the passphrase.
  `DaemonVaultGate` implements it; the daemon installs it on its session host with `with_vault_gate`,
  in place of `with_unlock_throttle`. `tddy-daemon` `vault_gate_wiring_acceptance` guards that, since a
  host with no gate compiles and asks nobody.
- `SessionSubjectResolver` moved to `tddy-accounts:api`.
- No behaviour changes in a daemon.
- Lines (production / tests): `tddy-accounts` 1,658 / 2,269; `records` 720 / 825; `:api` 115 / 0;
  `tddy-agent-launch` 36,241 / 18,374; `tddy-session-lifecycle` 20,516 / 36,714;
  `tddy-daemon` 7,049 / 18,404.
