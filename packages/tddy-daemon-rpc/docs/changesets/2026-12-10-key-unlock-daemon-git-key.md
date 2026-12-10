# 2026-12-10 — `SettlingGitKeyGate` settles the daemon's git key as the operation's OS user; the clone and the queue fetch call it first

**Type:** Feature
**PR:** [#1193](https://github.com/uppin/tddy-coder/pull/1193) (`#key-unlock` 5/7)

Added `git_key_gate.rs`: `SettlingGitKeyGate` implements
`tddy_worktree_service::git_key_gate::GitKeyGate` with n1's loader —
`settle_key_for_ssh_host` over an `OsUserShell` for the operation's OS user, the agent socket
resolved by an injectable `agent_socket_for`, the key loaded for the configured lifetime at the
daemon-host site. `KeyAsking::Caller` asks through the host's `OperatorPassphrase` with the
operation and wait the asking names; `KeyAsking::Nobody` prompts nobody — `KeyPrompting::FailFast`
— and the key's refusal is the answer, its own words naming the machine, the key and the fix. It
lives here rather than in `tddy-worktree-service`, which owns the port, because `tddy-spawn` (the
OS-user shell) sits above that crate.

The coordinate clone (`AddProjectToHost`, `CreateProject`) settles first
(`project/git_key_settling.rs::settle_the_clone_key`): the caller asked with the at-start wait, no
session in the prompt, then the clone runs in batch mode — `tddy-git`'s
`batch_mode_ssh_command` over the configured `git.ssh_command` — through every clone backend,
the environment passed whole. A remote not reached over SSH, or a host with no gate installed,
clones as before.

The work-queue git tools' fetch settles through `queue_ports.rs`
(`fetch_the_queue_remote`): the engines' fetch, and the fresh base fetch a `work_item_set_parents`
rebase runs before its rebase (the same fetch the engines run; the rebase had relied on the last
tracking-ref refresh). The calling session's owner is asked with the mid-session wait; a schedule
firing in the background asks `Nobody` and fails readably. A work-queue schedule armed through the
**tool** fires without settling — the gate cannot reach `DaemonStackTools` without growing the
recorded oversized `work_queue_tools.rs`; deferred to
`docs/dev/todo/2026-12-10-key-unlock-daemon-git-key-tool-armed-schedule-fetch-settles-nobody.md`.
