# 2026-12-31 — The account rules are a library part

**Type:** Refactor (#1660, `#flat-t4` n34b)

- New library `tddy-accounts/records` (`tddy-accounts-records`): the metadata keys a linked account is
  read by, account resolution, the acting identity and token, the Local gh host and identity, and the
  record form of a provider account. `tddy-accounts` re-exports none of it.
- `tddy-daemon-rpc` and `tddy-session-lifecycle` name it and `tddy-accounts:api` only. Rows P121 and
  P279 are cut.
- The daemon implements `ProviderAccountsPort` over the accounts service it serves
  (`runtime/mount_accounts.rs`), with its own two tests.
- No behaviour changes.
- Lines (production / tests): `tddy-accounts` 1,689 / 2,299; `records` 605 / 761;
  `tddy-agent-launch` 36,171 / 18,940; `tddy-daemon-rpc` 27,078 / 22,707;
  `tddy-session-lifecycle` 20,508 / 39,308; `tddy-daemon` 7,039 / 18,341.

**Next (34c, `feature/flat-t4/accounts-launch-ports`): P7** (`tddy-agent-launch` to `tddy-accounts`).
It needs a port that lists and stamps a session's vault accounts
(`SessionVaultAccountStore::{list, stamp_account_identity}`) and one for `settle_vault`, given to
`SessionAccountAccess`, `SessionVaultSettle` and `StartVault`.
