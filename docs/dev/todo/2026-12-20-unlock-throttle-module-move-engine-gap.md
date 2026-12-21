# TODO: restructure engine cannot move a module to a contracted new path

**Date**: 2026-12-20
**Category:** Future enhancement (tooling gap, not planned scope)
**Status:** Open

## What happened

`#vault-prompt` 3/5's changeset contracted `tddy-credentials/src/unlock_throttle.rs` as the
landing path for `tddy-github/src/auth_service/vault/backoff.rs` (`PassphraseBackoff`) plus the
`UnlockThrottle` in `auth_service/vault.rs`. The restructure engine's `move_module_to_crate`
lands the moved module under the **old** module name (`.../backoff.rs`), not the contracted
`.../unlock_throttle.rs` — probe evidence: `restructure check --deep` passes for the module move
alone, but the contracted shape is unreachable by engine alone.

## What was done instead

Operator decision (option A, 2026-12-20): the never-hand-move rule is waived for this seam
only. The throttle + backoff were hand-moved into `tddy-credentials/src/unlock_throttle.rs` in
the restructure-prerequisite commit, with the error-type swap (`Throttled` / `ThrottleStopped`
at `turn` / `allow`, mapped to RPC statuses at the 3 `tddy-github` call sites), and the auth
service holds an `Arc<UnlockThrottle>` it shares.

## What would close it

Teach `move_module_to_crate` (or a follow-up rename step in the same plan) to land the moved
module at a caller-named path, so a contracted rename-on-move needs no hand edit. Until then,
any changeset whose target shape renames on move should plan the hand-move commit explicitly
and ask for the waiver up front, rather than discovering it mid-`check --deep`.
