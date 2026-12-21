# 2026-12-20 — The serving daemon answers its own prompts through its prompt store

**Type:** Feature
**Streak:** `#vault-prompt` 2/5 (`operator-prompt-store`, #1271, base `feature/vault-prompt/loopback-secret-transport`)

The operator answers a prompt raised by the daemon that serves their UI through that daemon's own
session-bound store, in plaintext over the local link only — no LiveKit room, no Web Crypto on
this path. The store primes the caller's outstanding prompts, then streams each new prompt and
each resolution (answered, expired, withdrawn, declined), so dialogs close when their prompt
stops being answerable. A decline stops the waiting operation at once. Answers and declines are
operator-only and local-only (n1's `require_this_machine`); an agent's token is refused, and a
non-loopback dashboard is told to answer from Tddy Desktop or a browser on that machine.
Prompts of other daemons keep the per-host LiveKit path until n4.

- `tddy-service`: new `proto/operator_prompts.proto` (`OperatorPromptService`: feed, answer,
  decline), redacted `Debug` on the answer request.
- `tddy-host-service`: `host_prompts/reply.rs` (`PromptReply`), registry plaintext-answer /
  decline methods and the `PromptEvent` feed (`PromptResolution::Declined`), the
  `operator_prompt_store.rs` service impl, and `PromptReply` absorption in the askpass endpoint
  and the add-key host message.
- `tddy-screen-sharing`: the desktop sign-in consumer absorbs `PromptReply`.
- `tddy-daemon`: the service mounted on the HTTP router and the Desktop IPC roster.
- `tddy-hosts-web`, `tddy-web`, `tddy-session-web`: the add-key dialog, the start-form dialog and
  the inbox "Unlock key" item answer this daemon's prompts through the store and close on
  resolution; the LAN message names where to answer instead.
- `tddy-client-web`: generated TS client, the in-memory testkit backend, and `isThisMachineOrigin`
  (moved down from `tddy-workspace-web`, which re-exports it).
- `tddy-session-lifecycle`: the inbox notice's word for a declined prompt.

Docs updated: [hosts-screen-add-key.md](../../ft/web/hosts-screen-add-key.md) (the store section),
[clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md) (the start-form dialog),
[session-notifications.md](../../ft/daemon/session-notifications.md) (the inbox item).

Backlog closed: `docs/dev/todo/2026-12-19-host-prompt-stream-does-not-retract-a-withdrawn-prompt.md`
— the store's feed carries every resolution and the dialogs close on it (n4 adds resolutions to
the peer `StreamHostPrompts` feed). Audit trail ends here; the file is deleted.

Deferred with the stack-branch rule, not split here: `host_prompts.rs` 441 → 565 production
lines (this PR's feature code; n3, n4, n5 all touch it) and
`screen_sharing_service_tests.rs` 1373 → 1397 (test module in `src/`; same three successors
touch it). Recorded in `packages/tddy-host-service/docs/code-issues/oversized-file-host-prompts.md`
and `packages/tddy-screen-sharing/docs/code-issues/oversized-file-screen-sharing-service-tests.md`,
with the follow-up tracked in
`docs/dev/todo/2026-12-20-vault-prompt-operator-prompt-store-deferred-splits.md` (new).

Validation: `cargo clippy -p tddy-service -p tddy-host-service -p tddy-screen-sharing -p tddy-daemon
-p tddy-session-lifecycle -- -D warnings` clean, `cargo fmt --check` clean, 0
TODO(operator-prompt-store), leak check and stack-boundary checks clean. The [W]-stage scoped
`./test` re-run linked nothing: `ld.lld` crashed (Bus error, core dumped) linking the huge
`tddy-session-lifecycle` acceptance-test binaries with the disk 100% full (this worktree's
`target/` at 62G) — environmental, not a code failure; the [G]-stage scoped suites were green
(host-service 24 suites, service incl. redaction, screen-sharing, daemon, client-web 195,
workspace-web signin, store specs 8/8 under Xvfb). Full verification is CI's on the ready PR.
