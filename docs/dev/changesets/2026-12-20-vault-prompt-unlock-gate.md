# 2026-12-20 — A start on a locked vault asks for its passphrase and waits

**Type:** Feature
**Streak:** `#vault-prompt` 3/5 (`unlock-gate`, #1274, base `master` — n1 and n2 squash-merged
before the wrap, so the base collapsed to the trunk)

`start_here_body` settles the vault once, before the CLI/tool dispatch: an open vault passes at
once, a locked one is asked for, and an uninitialized one refuses the start with no prompt. The
gate is `tddy-accounts::settle_vault` — up to `MAX_VAULT_PASSPHRASE_TRIES = 3` asks through a
`VaultPassphraseAsker`, each answer opened slot-less through the daemon's one shared
`UnlockThrottle`, every refusal an operator-facing status naming the vault and the daemon. The
throttle moved from `tddy-github` into `tddy-credentials` in the restructure-prerequisite commit
(hand-moved under the operator's waiver; the engine gap stays open in
`docs/dev/todo/2026-12-20-unlock-throttle-module-move-engine-gap.md`), and `UnlockVault` shares
it, so the prompt is no second guessing path. The start's asker bounds the wait (`AtStart` at the
form, `MidSession` in the orchestrator's inbox for an agent-tool start), ends it at once on
cancel, and never outlives the start's deadline. The prompt kind travels the whole stack — proto
values, kind-agnostic `PromptAbout`, inbox notices by kind, the start-form dialog and the inbox
"Unlock vault" item answered through n2's store.

- `tddy-credentials`: `unlock_throttle.rs` (moved in), `sessions/prompt_open.rs`
  (`open_from_prompt`: Argon2 outside the lock, seal + register under it, no unlock slot);
  `sessions.rs` gains only the `mod` line (504 → 506 production lines, over budget on arrival —
  recorded, not split).
- `tddy-github`: the auth service holds the shared `Arc<UnlockThrottle>`; `backoff.rs` removed.
- `tddy-accounts`: `vault_gate.rs` (`VaultPassphraseAsker`, `settle_vault`, `VaultRefusal`).
- `tddy-host-service`: `PromptKind::VaultPassphrase`, kind-agnostic `PromptAbout`
  (`host_prompts/about.rs`), `askpass/vault_passphrase.rs`; `host_prompts.rs` 565 → 571 (recorded,
  split deferred to post-stack); `operator_prompt_store.rs` stops double-delivering a prompt the
  prime/follow gap would otherwise emit twice.
- `tddy-service`: `HOST_PROMPT_KIND_VAULT_PASSPHRASE`, `HOST_PROMPT_OPERATION_VAULT_SESSION_START`,
  `activity.PassphraseKind`, `session STEP_VAULT_UNLOCK`; `tddy-client-web` and
  `tddy-rust-typescript-tests/gen` regenerated (`protoc-gen-es` output, never split by hand).
- `tddy-agent-launch`: `start_vault_unlock.rs` (the gate's one call in `start_here_body`); the
  rebase onto `master` also named the new step in `start_task_log.rs`.
- `tddy-daemon-kernel` / `tddy-session-activity`: the `PassphraseNotice` kind on the wire.
- `tddy-session-lifecycle`: notice texts by kind; `tddy-tool-engine`: the `progress_fold` arm.
- `tddy-daemon` / `tddy-daemon-auth`: vaults + shared throttle on the served build
  (`mount_host.rs` 543 → 548, `auth.rs` 566 → 576; both recorded, splits deferred).
- `tddy-web` / `tddy-session-web` / `tddy-hosts-web` / `tddy-desktop`: the "Unlock the credential
  vault on <daemon>" copy on the form, the inbox item and the dialog.

Docs updated: [session-auth.md](../../ft/daemon/session-auth.md) (the start's vault gate),
[session-notifications.md](../../ft/daemon/session-notifications.md) (the "Unlock vault" item),
[provider-accounts.md](../../ft/daemon/provider-accounts.md) (the start default),
[create-session-package.md](../../web/create-session-package.md) (the form dialog),
[tddy-desktop-tauri.md](../../desktop/tddy-desktop-tauri.md) (the Desktop notification).

Backlog closed: none — every `## Prerequisites` verdict is DURING / note / reference, and the
engine-gap entry stays open (the gap is unfixed). Audit trail ends here.

Deferred with the stack-branch rule, not split here: `sessions.rs` 504 → 506 (+2, the planned
`mod` line; successors n4/n5 work these flows), `auth.rs` 566 → 576, `mount_host.rs` 543 → 548
(split operator-deferred), `host_prompts.rs` 565 → 571 (n4 extends this file). Recorded in
`packages/tddy-credentials/docs/code-issues/oversized-file-sessions.md` (new),
`packages/tddy-daemon-auth/docs/code-issues/oversized-file-auth.md`,
`packages/tddy-daemon/docs/code-issues/oversized-file-mount-host.md`, and
`packages/tddy-host-service/docs/code-issues/oversized-file-host-prompts.md`.
The `tddy-rust-typescript-tests/gen/*_pb.ts` files print over budget (generated `protoc-gen-es`
output) and are never split by hand, like `*/src/gen/*`.
