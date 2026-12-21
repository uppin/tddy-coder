# 2026-12-20 — The shared unlock throttle and the prompt's slot-less open

**Type:** Feature

`unlock_throttle.rs` is the daemon's one throttle over vault passphrases, moved here from
`tddy-github` in the restructure-prerequisite commit (hand-moved under the operator's waiver; the
engine gap stays open). `sessions/prompt_open.rs` adds `open_from_prompt`: the Argon2 derivation
runs outside the lock, then `seal_pending` + `register` under `transitions` — minting no unlock
slot. `sessions.rs` gains only the `mod` line (504 → 506 production lines, over budget on
arrival). Recorded in [`oversized-file-sessions.md`](../code-issues/oversized-file-sessions.md).

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
