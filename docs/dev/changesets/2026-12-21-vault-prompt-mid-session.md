# 2026-12-21 — A running session's vault reads ask for the passphrase mid-session

**Type:** Feature
**Streak:** `#vault-prompt` 5/5 (`mid-session-vault-unlock`, #1278, base
`feature/vault-prompt/peer-prompt-relay`)

A vault that locks again after the start — its idle lifetime ran out, or the start met it
locked — no longer fails the session's interactive reads. The agent's `github-token` call, the
work-item git tools, the work-queue tools and a resume settle the calling session's owner's
vault first through the gate the start uses (`settle_vault`), raising a vault passphrase prompt
in that session's inbox, naming the session and the operation, and waiting the mid-session
ten minutes (a resume: the at-start two). The answer opens the vault slot-less and the read
proceeds; a cancel, a decline or an expiry fails the call naming the vault and the daemon, and
an unanswered wait withdraws its prompt. A `github-token` handler pinned `Refused` because the
start met the vault locked re-resolves over the start's assignments once that settle opens it;
any other refusal stays pinned ([W] fix `6574227`: only a settle that ran lifts the pin, so a
start that was refused keeps refusing). Background reads — the trunk watch, PR status, a
schedule firing — never ask and stay refused while the vault is locked, as before. Concurrent
settles of one owner's vault share the one prompt; one wrong answer counts once against the
shared throttle. End to end: a start forwarded to a peer with a locked vault, and that
session's later `github-token` call, are both unlocked from the serving daemon's store.

- `tddy-accounts`: `VaultOperation::{AgentGithub, WorkItemGit, WorkQueue, Resume}`; the gate
  itself unchanged.
- `tddy-service`: the matching `HostPromptOperation` / `PassphraseOperation` values; regenerated
  TS under `tddy-client-web` / `tddy-rust-typescript-tests` (never split by hand).
- `tddy-agent-launch`: new `session_vault_settle.rs` (`SessionVaultSettle::mid_session`,
  `before_resume`, per-owner coalescing); `SessionGithubCredential::github_token` settles before
  reading and re-resolves a Refused-because-locked pin only after that settle; resume paths
  (`svc_resume_session.rs`, `opencode_cli_spawn/resume.rs`,
  `svc_resume_sandboxed_cli_harness_session.rs`) settle before resolving the account.
- `tddy-daemon-rpc`: `DaemonStackTools` and its port move out of `work_queue_tools.rs` into
  `work_queue_tools/stack_tools.rs` (mechanical, two `restructure` plans, no behaviour change);
  async pre-gates before `run_blocking` in the work-item git tools' token closures and in
  `DaemonStackTools`, `FailFast` for background callers.
- `tddy-host-service`: an ask whose mid-session wait ends unanswered withdraws its prompt as it
  expires ([W] fix `6574227`), instead of leaving it pending until its real-clock expiry or the
  next prompt's reap.
- `tddy-session-lifecycle`: the background-never-prompts acceptance guard.

Docs updated: [session-auth.md](../../ft/daemon/session-auth.md) (a running session settles the
vault before its interactive reads),
[clone-ssh-passphrase.md](../../ft/daemon/clone-ssh-passphrase.md) (the vault pre-gate behind
the git tools),
[`module-layout.md`](../../../packages/tddy-agent-launch/docs/module-layout.md)
(`session_vault_settle.rs`, the re-resolve rule). Known limit, stated in the PRD this wrap
deletes and recorded here: a session running since before this node keeps the old fail-fast
behaviour on a locked vault until it is resumed or restarted, the same shape as the
pre-existing-session hook-token limit in
`docs/dev/todo/2026-12-19-pre-existing-sessions-have-no-hook-token-for-git-ssh.md` (open).

Backlog: nothing closed — the prerequisites were `during`/`reference`, and the deferred-splits
entry (`2026-12-20-vault-prompt-operator-prompt-store-deferred-splits.md`) stays open post-stack.
Stale `Claimed by: #1193` lines removed from
`2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md` and
`2026-10-17-daemon-git-over-ssh-beyond-the-clone-cannot-ask-for-a-passphrase.md` (#1193 merged
2026-12-10); both entries stay open, unowned. Code issue closed:
`packages/tddy-daemon-rpc/docs/code-issues/oversized-file-work-queue-tools.md` —
`work_queue_tools.rs` 527–529 → 347 total lines (28 by the first-`#[cfg(test)]` convention;
`stack_tools.rs` holds the moved 251), deleted at this wrap. Touched-file gate: no non-test
source this PR changed reaches 500 production lines (`session_acting_identity.rs` 830 total /
141 by convention, `endpoint.rs` 167, `stack_tools.rs` 251). `host_prompts.rs` untouched, its
record stands.

Final numbers at wrap: `cargo check -p tddy-agent-launch -p tddy-host-service`,
`cargo clippy -p tddy-agent-launch -p tddy-host-service -- -D warnings`, `cargo fmt --check`
clean; zero `TODO(mid-session-vault-unlock)`; Rust tests run on CI post-ready (this worktree
runs no local `cargo test`).
