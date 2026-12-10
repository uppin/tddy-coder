# 2026-12-10 — An agent's git over SSH waits for its operator to unlock a locked key

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7, stacked on the
prompt-inbox node)

A session's coding agent runs `git fetch`, `git pull` and `git push` in its worktree on the daemon
host. When the forge key has a passphrase and is not in the agent, that git failed with
`Permission denied (publickey)` — the operator learned of it only from the transcript. Now the
agent's git reaches ssh through the `tddy-tools git-ssh` wrapper (`GIT_SSH_COMMAND`), which asks the
session's host over the toolcall channel (`ssh-key`, the sibling of `github-token`) to settle the
key before ssh runs. A locked key is asked for with the mid-session ten-minute prompt, named for the
session and the agent's git, in the owner's inbox and on their Desktop; on the answer the key is
loaded into the OS user's agent for the configured lifetime and the git command proceeds. The
wrapper prints one waiting line to stderr past a short grace, cancels and expiries fail the git at
once readably, no session means no prompt, and no passphrase or answerable token ever reaches the
agent's process tree.

Per package: `tddy-toolcall` (the verb and the client), `tddy-tools` / `tddy-tools-cli` (the
wrapper), `tddy-agent-launch` (the handler and the environment), `tddy-spawn` (the spawn allowlist),
`tddy-host-service` / `tddy-session-lifecycle` / `tddy-coder` / `tddy-cli-sessions` (the handler
binding beside `github-token`). Shipped state: [An agent's own
git](../../ft/daemon/clone-ssh-passphrase.md#an-agents-own-git).

Operator decisions, 2026-12-09: load the key into the agent (no plaintext or answerable token in
the agent's process tree); block while showing a notice; the ten-minute mid-session wait. The
toolcall channel was chosen as the `github-token` precedent: session-authenticated, per call, no new
secret in the environment.

Verified by the fifteen operator-approved acceptance tests written red at the contract
(`git_ssh_unit` 4, `git_ssh_cli` 4, `agent_git_ssh_acceptance` 5), plus scoped package runs and
clippy on the nine touched packages. One measured consequence recorded: the ssh-key dispatch grew
`listener.rs` past its standing oversized-file record again (828 → 868), deferred with the
no-splits-outside-sweep-PRs rule —
[`2026-12-10-agent-git-key-grew-two-over-budget-files.md`](../todo/2026-12-10-agent-git-key-grew-two-over-budget-files.md).
