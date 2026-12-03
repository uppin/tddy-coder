# 2026-12-03 — A target session's git key is checked at start and resume, and agent forwarding is opt-in

**Type:** Feature

Node 1 of the `#target-key` stack (PR #1102; node 2 #1103 — the New-session checkbox — and node 3
#1104 — the passphrase prompt — build on it). Feature:
[`docs/ft/daemon/target-session-ssh-key.md`](../../ft/daemon/target-session-ssh-key.md).

- **tddy-remote-shell** — `AgentForwarding` (off by default); `SshShell` runs
  `-o ForwardAgent=no|yes` and `CoderShell` passes `--forward-agent` only when opted in, on one-shot
  and interactive commands alike; `RemoteShell::agent_forwarding()` (delegated by `RecordedShell`,
  carried by `InMemoryShell`); the new `PinnedAgentShell` prefixes every command it runs — one-shot,
  streamed, interactive — with `SSH_AUTH_SOCK="$HOME/.ssh/tddy-agent.sock"; export SSH_AUTH_SOCK;`.
- **tddy-changeset** — `SessionTarget::{Ssh, Coder}` each carry `forward_agent` (serde default
  `false`, never written when false, old records read as not forwarding), with
  `forwarding_agent(bool)` / `forwards_agent()`.
- **tddy-service** — `StartSessionRequest.forward_ssh_agent = 52`.
- **tddy-tool-engine** — `StartSessionArgs.forward_ssh_agent`, mapped into the request, offered in
  the schema only together with `target` (an `allOf` rule requires it); the web parity fixture
  regenerated.
- **tddy-agent-launch** — the new `target_git_key` module: `git_ssh_host_of`,
  `check_git_key_on_the_target` (identity files from the target's own `ssh -G`, passphrases via
  `ssh-keygen -y -P ''`, the target's agent via `ssh-add -l`, the stable link refreshed whenever an
  agent was found), the typed `TargetGitKey` / `TargetKeyRefusal::{NoKey, PassphraseWithoutAgent,
  NotLoaded, NoPublicHalf}` / `TargetKeyCheckFailure::{Refused, Unreachable}` with
  `FAILED_PRECONDITION` / `UNAVAILABLE` statuses; `require_the_git_key_on_the_target` skips a
  forwarding shell; `start_cli_harness` runs the check right after the agent probe (the URL is the
  registered project's `git_url`, or for a `repo_path` start the repo's `origin` read on the
  target), `resume_cli_harness` with the worktree's `origin` on the target before anything is
  re-wired; `shell_for_target` / `shell_for_coder_target` build the record's forwarding choice into
  the transport and `shell_for_session_target` wraps a non-forwarding shell in `PinnedAgentShell`;
  `transport_client_from` hands the daemon's `SSH_AUTH_SOCK` to the transport client only when the
  shell forwards; `forwarded_agent_link` / `with_forwarded_agent_link` refresh the per-tmux-session
  forwarded link on every attach; `refuse_a_target_combination` refuses `forward_ssh_agent` without
  a `target`.
- **tddy-session-lifecycle** — the acceptance suite `target_git_key_session_acceptance`: a refused
  start creates no clone, no worktree and no record; a resume of a session whose target's key has
  since gained a passphrase is refused before anything is re-wired, and the agent does not run
  again.

Backlog closed: `2026-11-28-coder-target-no-ssh-agent-forwarding` (both of its open proposals —
opt-in forwarding, and an agent pane robust to tmux — are delivered here).

Code issues measured at the wrap: `oversized-file-remote-agent-launch` 653 → 674 (+21, the planned
`transport_client_from` seam; stays open, unclaimed); `oversized-file-coder` (tddy-remote-shell)
524 → 546 (the planned forwarding builder and conditional argument; stays open, unclaimed);
`oversized-file-opencode-cli-spawn-resume` first recorded at 541 (534 on `master`, +7 for the one
wiring call; the split deferred to after the stack lands). The new `target_git_key.rs` is 493
production lines.
