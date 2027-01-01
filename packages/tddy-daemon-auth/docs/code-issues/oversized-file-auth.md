# oversized-file: auth.rs — the daemon's auth service wiring

**Location:** `packages/tddy-daemon-auth/src/auth.rs`
**Category:** oversized-file
**Detected:** 2026-09-24 by the `/pr-wrap` file-length gate on #510 (`#keyring` 3/9)
**Metrics:** **567 production lines** (2026-11-26, #1047 at its wrap; 579 on `origin/master`), counted to the first `#[cfg(test)]` · budget 500 · ~1.13× over
**Thresholds breached:** length 579 > 500
**Restructure:** required — module seams (see below); `build_auth_entries_admitting` was cut to 58 lines and 5 parameters by `#satellite` 16/16, which also moved the provider and vault helpers it calls into `auth/entry_parts.rs`
**Status:** Open — partially fixed 2026-10-22 by `#satellite` 16/16 (616 → 569, still 69 over). Left there on purpose: the file was 622 when the `#satellite` stack started and the stack only shrank it, so it is outside the sweep's "what the stack added or grew" scope; the next seam is the `mint_live_kit_token` / `build_token_service_entry` group. Split deferred with the developer's consent during #510's wrap, to a follow-up after the `#keyring` stack lands — `docs/dev/todo/2026-09-24-keyring-store-deferred-oversized-file-splits.md`

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-09-24 | 499 → 596 | #509 (`#keyring` 2/9) pushed it across the budget, as #509's wrap measured it (`docs/dev/todo/2026-09-24-keyring-desktop-login-grew-thirteen-over-budget-files.md`) |
| 2026-09-24 | 570 → 612 | #510 before its latest rebase, as its validation run measured it |
| 2026-09-24 | 576 → 619 | `origin/master` `35cf2913` (after #508 and #509 squash-merged) → #510 HEAD: `+43`, the credential-vault construction over `auth_storage` and the half-login rule extended to "cannot open" (`auth.rs:168-275`) |
| 2026-09-24 | 576 → 622 | #510 at wrap: `+3` more, the vaults built through `pending_logins::credential_vaults_in` so they carry `github.pending_login_ttl_seconds` (the lifetime's startup logs and the expiry sweep live in the new `pending_logins.rs`, not here) |
| 2026-09-24 | 622 → 622 | #510's post-wrap follow-up, net `0`: `pending_logins.rs` became `vault_lifetimes.rs` when its sweep took on idle open vaults; the `let ttl` line went, and one came back — `let lifetimes = VaultLifetimes::of(github)?`, which applies both lifetimes' defaults and ceilings and stops the daemon past one, before the `auth_storage` arm. The resolution, the startup logs and the sweep live in `vault_lifetimes.rs` (167 lines), not here |
| 2026-10-07 | 622 → 622 | #515 (`#keyring` 8/9), unchanged: its new `github_account_linking_provider` (+25) lives in its own module, `account_linking_provider.rs`, so this file only widened `GitHubProviderKind` and `github_provider_kind` to `pub(crate)` for it. Same `awk` count on `origin/master` and HEAD. Split remains deferred |
| 2026-10-18 | 622 → 619 | #626 (`#satellite` 4/13), −3: the `TokenGenerator` construction in `build_token_service_entry` and `mint_live_kit_token` leaves for the injected `RoomTokenMinter`, offset by the `minter` parameters. Improved, not clean; split remains deferred |
| 2026-10-20 | 619 → 616 | #632 (`#satellite` 10/13), −3: the token TTL stops naming `tddy_livekit::DEFAULT_LIVEKIT_JWT_TTL_SECS`; the six-hour constant lives in `token_provider.rs` as `ROOM_TOKEN_TTL`, so the call collapses to one line. Improved, not clean; split remains deferred |
| 2026-10-22 | 616 → 569 | `#satellite` 16/16 (the sweep), −47: `build_auth_entries_admitting` went from 111 lines and 6 parameters to 58 and 5 (three `extract_method`s, then by hand with the developer's consent a `let … else`, `provider_auth_entry`, and `web_host`/`web_port` folded into one tuple), and the four helpers it calls (`provider_auth_entry`, `probed_credential_vaults`, `session_user_resolver`, `livekit_token_service_entry`, 105 lines) moved to `auth/entry_parts.rs` by `move_item`. Improved, not clean; the next seam is the `mint_live_kit_token` / `build_token_service_entry` group |
| 2026-10-25 | 569 → 579 | #765, +10, measured at its wrap against `origin/master` `a618ef29d`: the `dev_vault::vaults_without_passphrase` check beside `VaultLifetimes::of`, and `auth_service_entry`'s `vaults_without_passphrase` parameter and doc. The check itself lives in its own module, `dev_vault.rs`. Not split there; the next seam is still the `mint_live_kit_token` / `build_token_service_entry` group |
| 2026-11-09 | 579 → 579 | unchanged by #859 (`#agent-tools` 31/32), which touched only this file's tests (fixtures write `users.yaml`) |
| 2026-11-26 | 579 → 567 (−12) | **better** by 12 in #1047 (`#fs-port` 3/13): `probe_writable` and `ensure_owner_only_dir` collapse into one `probe_writable_on` through `create_dir_all_with_mode`. Improved, still over; the next seam is still the `mint_live_kit_token` / `build_token_service_entry` group |
| 2026-12-06, #1177 gate | 567 → 566 (−1) | #1177 (optional `github:`): the two no-sign-in exits share one `AuthBuildResult::without_sign_in` constructor, the dead `unauthenticated()` is deleted, and `build_auth_entries` loads its key unconditionally (D1) — the session identity moved to `session_identity.rs` and the token-service gate to `mapped_login.rs`. Improved, still over; the next seam is still the `mint_live_kit_token` / `build_token_service_entry` group |
| 2026-12-21, #1274 gate | 566 → 576 (+10) | #1274 (`#vault-prompt` 3/5): the daemon's one shared `UnlockThrottle` (`unlock_throttle: Arc<UnlockThrottle>` field, `with_unlock_throttle` seam, threading through the entries build) so the start's vault prompt and `UnlockVault` share one backoff. Planned scope; the split stays deferred — the next seam is still the `mint_live_kit_token` / `build_token_service_entry` group |
| 2026-12-26 | 579 | **worse** by 3 (576 → 579): `#flat-deps` 12/15 (#1382), signature growth: the `Fs` port is passed on to the crates that now take it. Split deferred: under the 5-line bound this streak restores |
| 2026-12-28 | 579 → 579 | #1472 (`#flat-ports` 2/16): touched and **unchanged** by it — the `use` paths switch to the kernel's `:api` and the config library, and one test names the identity prefix directly instead of `daemon_rpc_identity`. Still over; the next seam is still the `mint_live_kit_token` / `build_token_service_entry` group |
| 2026-12-31 | 579 → 579 | `#flat-t4` 33: touched and **unchanged** by it — `use` paths name the session-tokens library and two calls became `SessionTokens` methods. Still over; the next seam is still the `mint_live_kit_token` / `build_token_service_entry` group |
| 2027-01-01 | 524 → 528 (+4) | `#flat-t4` 33b, both counted the same way (lines before the first `#[cfg(test)]`): `build_token_service_entry` takes the function that builds the gated mint, and its doc says what that function owes. Still over; the split is not part of that change, and the next seam is still the `mint_live_kit_token` / `build_token_service_entry` group |

## Why it grew, and why it is not split in #510

#508 and #509, the two stack parents that edited this file, are merged. #510 adds the construction
of `SessionVaults` over `auth_storage` and wires it into the auth service. Splitting the file inside
a security-sensitive feature PR would bury the reviewable diff, and #511 still touches it; the
developer deferred the split during #510's wrap.

## What would close it

Take the file under 500 with the `code-restructuring` skill, after `#keyring` lands. Candidate seams
(re-derive with `restructure anchors` against the tree of the day):

| Seam | Items |
|---|---|
| A | the provider/config resolution helpers `build_auth_entries_admitting` calls |
| B | the credential-vault construction and the `auth_storage` owner-only directory check |

Seam B alone is roughly the growth #510 added; together they leave the entry-point builders.
