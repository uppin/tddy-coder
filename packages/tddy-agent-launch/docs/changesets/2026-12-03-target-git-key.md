# 2026-12-03 — The target's git key is probed at start and resume, and its agent is pinned

**Type:** Feature

Node 1 of `#target-key` (PR #1102). The new `target_git_key` module asks a target, through its
login shell, whether the key its git will use for the project's remote works without the
operator's machine: the identity files its own `ssh -G <git host>` names, each probed with
`ssh-keygen -y -P ''`, matched against the target's own agent (`ssh-add -l`, found from the login's
`SSH_AUTH_SOCK` and the usual well-known sockets) — and points `~/.ssh/tddy-agent.sock` at that
agent whenever it finds one. The decision is typed (`TargetGitKey`,
`TargetKeyRefusal::{NoKey, PassphraseWithoutAgent, NotLoaded, NoPublicHalf}`,
`TargetKeyCheckFailure::{Refused, Unreachable}`), the refusal naming target, git host, key and fix.

`require_the_git_key_on_the_target` skips a shell that forwards the operator's agent.
`start_cli_harness` runs the check right after the agent probe — the URL is the registered
project's `git_url`, or for a `repo_path` start the repo's `origin` read on the target;
`resume_cli_harness` with the worktree's `origin` on the target, before anything is re-wired.
`shell_for_target` / `shell_for_coder_target` build the record's forwarding choice into the
transport; `shell_for_session_target` wraps a non-forwarding shell in `PinnedAgentShell`;
`transport_client_from` hands the daemon's `SSH_AUTH_SOCK` to the transport client only when the
shell forwards; `with_forwarded_agent_link` refreshes `~/.ssh/tddy-agent-<tmux session>.sock` on
every attach of a forwarding session; `refuse_a_target_combination` refuses `forward_ssh_agent`
without a `target`.

Acceptance: `tests/target_git_key_acceptance.rs` (real `ssh-keygen`/`ssh-agent` in a throwaway
login; only `ssh -G` stood in) and the cross-package
`target_git_key_session_acceptance` in `tddy-session-lifecycle` — a refused start creates no clone,
no worktree and no record; a resume is refused before anything is re-wired.
