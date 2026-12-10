# 2026-12-10 — The daemon's own git asks its caller for a locked key

**Type:** Feature
**PR:** [#1193](https://github.com/uppin/tddy-coder/pull/1193) (`#key-unlock` 5/7, stacked on the
agent-git-key node)

Several git operations over SSH are run by the daemon itself — a worktree's push and pull and its
sync-state read, adding a project to a host (the clone), and the work-queue git tools' fetch — and
none of them could ask for a key passphrase: a locked key not in the agent failed with
`Permission denied (publickey)` or waited behind a missing terminal. Now each of them settles the
remote's SSH key first, through the host's key gate, and only then runs git:

- **PushWorktree** asks the caller about a push, **PullWorktree** and the sync-state read about a
  fetch, each with the mid-session wait and the prompt naming the session and the operation. The
  settled remote is the branch's upstream's, or the publish remote when unpublished; the destination
  is the remote's configured URL — before any `insteadOf` rewrite — with its port as `-p`. A remote
  not reached over SSH settles nothing.
- **The add-project and create-project clones** ask the caller with the at-start wait (120 s), no
  session in the prompt, then clone in batch mode with the configured `git.ssh_command`'s options
  kept.
- **The work-queue git tools' fetch** — the engines' fetch, and the fresh base fetch a
  `work_item_set_parents` rebase now runs — asks the calling session's owner with the mid-session
  wait.
- **With nobody to ask** (a background operation) the fetch fails at once, readably, naming the
  key, the host and `ssh-add <key>`, and raises no prompt.

Per package: `tddy-worktree-service` owns the port (`GitKeyGate`, `KeyAsking`,
`settle_the_remote_key`) and settles before the worktree sync's git, through the session-sync
handler; `tddy-daemon-rpc` owns the implementation (`SettlingGitKeyGate` — n1's loader over the
OS-user shell, `FailFast` for nobody) and settles before the coordinate clone and the queue fetch;
`tddy-git` owns the batch-mode command (`batch_mode_ssh_command`); `tddy-session-lifecycle` carries
the host install (`DaemonSessionHost::with_git_key_gate`); `tddy-daemon` builds the gate once
beside the askpass endpoint and hands it to all three. Shipped state: [The daemon's own
git](../../ft/daemon/clone-ssh-passphrase.md#the-daemons-own-git).

Operator decisions, 2026-12-09: every daemon-host git operation prompts; a caller-initiated
operation prompts its caller; an operation with no session fails readably; 120 s at start, 10 min
mid-session. `service.rs` (recorded oversized) takes only the field and its module declaration; the
builder and the settle call live in `service/git_key_gate.rs` and `service/inspector.rs`.

Verified by the eleven operator-approved acceptance tests written red at the contract
(`worktree_key_gate_acceptance` 4, `add_project_key_gate_acceptance` 3,
`settling_git_key_gate_acceptance` 2, `batch_mode_ssh_command` 2), the queue-fetch wiring test
written in green (`the_queue_fetch_asks_the_agents_session_owner`, driven through
`work_item_set_parents`), and the work-item git tools' suite (13/13); scoped package runs, clippy
and fmt on the five touched packages. One measured consequence recorded: the coordinate handlers'
complexity record grew by 9 (the settle call and the batch-mode env handed to the clone), and
`service.rs` grew by 3 within the operator's allowance. One deferral: the work-queue **tool-armed**
schedule's fetch cannot reach the gate without growing the recorded oversized `work_queue_tools.rs`
— [`2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md`](../todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md).
