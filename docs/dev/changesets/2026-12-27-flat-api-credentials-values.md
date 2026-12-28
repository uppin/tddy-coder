# 2026-12-27 — The credential values move into tddy-credentials' api

**Type:** Refactor

- `tddy-credentials`' existing `:api` (`tddy_credentials_api`, built from `api/`) gains the crate's
  values: `SecretString`, `SecretBytes`, `CredentialRecord`, `Tombstone`, `VaultEntry`,
  `FIRST_VERSION`, `VaultState`, `Retained`, `Reset`, `Clock`, `PENDING_LOGIN_LIFETIME`,
  `Throttled`, `ThrottleStopped`, `FREE_WRONG_PASSPHRASES`, `VaultError`,
  `MAX_PASSPHRASE_CHARS` and `UnlockKey` (its wire form, with the hex codec it is written in,
  `api/hex.rs`). The crate re-exports them all; the vaults, the passphrase throttle and the store
  stay in the implementation, and the key bytes stay behind `UnlockKey`'s own methods.
- `tddy-credential-sync` and `tddy-remote-shell` (production and tests) and `tddy-host-service`
  (its tests) now depend on the interface alone. Their Cargo manifests drop the
  `tddy-credentials` dependency — the api crates have no Cargo packages; Bazel is the only build
  of the interfaces, so the edge is carried by the BUILD `deps`/`dev_deps` alone — and
  `Cargo.lock` loses the three edges.
- Three allowlist rows are cut (`P99` `tddy-credential-sync → tddy-credentials`, `P224`
  `tddy-remote-shell → tddy-credentials`, `T18` `tddy-host-service → tddy-credentials`) and their
  `MAY_STAY` lines with them; the flat-dependency guard is green with the rows deleted. Allowlist
  total: 540 → 537 rows (487 → 485 `P`, 53 → 52 `T` on the changeset baseline; the guide's
  chronology records 491 → 489 `P`, 53 → 52 `T` on the branch's base).
- No behaviour change: every existing test kept its assertions; a test changed only its `use`
  paths and the targets it depends on. The key-material wipe proof moved from `secret.rs`'s tests
  to `vault.rs`'s (the ciphers it names are the implementation's).
- File-length gate (measured): `engine.rs` 529 → 529 (first `oversized-file-engine` record,
  unchanged by this PR), `sessions.rs` 530 → 500 (at budget — the `oversized-file-sessions`
  record is closed), `vault.rs` 603 → 542 (better; record narrowed).

Node n3 of `#flat-api`, stack `credentials-values` position 1 of 3 (#1458; n6 and n8 consume
these values).
