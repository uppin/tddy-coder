# 2026-12-27 — The credential values move into tddy-credentials' api

**Type:** Refactor

- The crate's `:api` (`api/` → `tddy_credentials_api`) gains the values: `SecretString`,
  `SecretBytes`, `CredentialRecord`, `Tombstone`, `VaultEntry`, `FIRST_VERSION`, `VaultState`,
  `Retained`, `Reset`, `Clock`, `PENDING_LOGIN_LIFETIME`, `Throttled`, `ThrottleStopped`,
  `FREE_WRONG_PASSPHRASES`, `VaultError`, `MAX_PASSPHRASE_CHARS` and `UnlockKey` — its wire form,
  with the hex codec it is written in (`api/hex.rs`). All are re-exported by `tddy-credentials`.
- The key bytes stay behind `UnlockKey`'s own methods: `expose_key` borrows them for the vault's
  one key derivation, `open_slot_in` is a free function of the vault again, `duplicate` and
  `is_the_same_key_as` are public (the registry needs them), `UnlockKey::new` is the vault's
  constructor for a freshly minted slot key.
- The vaults, the passphrase throttle and the store stay in the implementation; `record.rs` and
  `secret.rs` moved wholesale into `api/`, and the key-material wipe proof moved from `secret.rs`'s
  tests to `vault.rs`'s (the ciphers it names are the implementation's). The hex codec's round-trip
  test moved with it into `api/hex.rs`.
- No behaviour change; the crate's own suites stayed green unchanged.
- File-length gate (measured): `sessions.rs` 530 → 500 production lines — at budget; the
  `oversized-file-sessions` code-issue record is closed. `vault.rs` 603 → 542 — better; its record
  stays open, narrowed.

Node n3 of `#flat-api` (#1458).
