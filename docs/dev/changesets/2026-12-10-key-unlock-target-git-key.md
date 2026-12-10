# 2026-12-10 — A target agent's git, and an agent-tool start, ask the session's owner for a locked key

**Type:** Feature
**PR:** [#1196](https://github.com/uppin/tddy-coder/pull/1196) (`#key-unlock` 7/7, the stack's last
node, stacked on the target-connection-key node)

Two gaps remained on targets. A target session's key is checked at start and resume, but it can
leave the target's agent later — its lifetime ends, the target restarts the agent, someone runs
`ssh-add -D` — and the agent's next git command then failed with no way back. And a start or resume
made through an agent tool failed fast on a locked key, because when the check shipped (#1104)
there was nowhere the owner would see a prompt. Now:

- **A target agent's git reaches ssh through `tddy-tools git-ssh`**, the same wrapper a local
  agent's git uses: the target agent's environment carries
  `GIT_SSH_COMMAND=tddy-tools git-ssh`, and no askpass helper and no token reach the target. On a
  target — no toolcall socket — the wrapper asks the session's daemon over the same own-session
  path `tddy-tools notify` and `rename-session` use, with **no deadline**: the settle waits as long
  as the owner needs.
- **`SettleOwnSshKey`** (the activity service, authenticated exactly as `RenameOwnSession` is — the
  session-type check, then the `hook_token` comparison) hands the request to the daemon-wide
  settle, which resolves the session the request names to its recorded owner and its target's shell
  — the same seam a target tab resolves through — and settles the key **on the target**: the owner
  is asked with the context `{session, AgentGit}` and a 10-minute wait, the answer runs
  `ssh-add -t <lifetime>` on the target, and the outcome — `READY`, `REFUSED` with its reason,
  `EXPIRED`, `CANCELLED` — travels back as the wrapper's exit. Nothing secret crosses in either
  direction. A forwarded-agent session skips the whole check.
- **An agent-tool start asks instead of failing fast.** A start the `StartSession` exec tool or
  `spawn_conversation` made — the session it acts for named in `orchestrator_session_id` — asks the
  orchestrating session's owner through the inbox with the mid-session wait, for the clone
  (`Clone`) and for the daemon host's dial of the target (`TargetConnection`) alike; the prompt
  outlives the tool call, and a cancelled or expired one fails the start readably. A daemon with no
  askpass endpoint, or a caller with no GitHub user, still fails fast.

Per package: `tddy-agent-launch` owns the target handler (`TargetSshKeyHandler`, n1's loader over
the session's target shell) and the daemon-wide settle (`TargetSessionsSshKeys`,
`LaunchSessions::own_session_ssh_keys`), and owns the start rule (`start_prompting`); 
`tddy-session-activity` owns the RPC (`settle_own_ssh_key_impl` over the `OwnSessionSshKeys` port
n7's contract published); `tddy-session-lifecycle` wires the port into the served activity service;
`tddy-tools` owns the wrapper's remote branch (`request_ssh_key_over_the_daemon`, and the
`Transport` call without a deadline); `tddy-service` publishes the RPC and its messages. The
wrapper's CLI-level behaviour on a target is pinned in `tddy-tools-cli`
(`git_ssh_over_daemon_cli`). Shipped state:
[A target session's git key](../../ft/daemon/target-session-ssh-key.md).

Operator decisions, 2026-12-09: mid-session target git prompts; tool-started starts prompt the
owner through the inbox; the agent-tool **resume** half waits for the `opencode_cli_spawn/resume.rs`
split (the file is recorded oversized and claimed — see
`packages/tddy-agent-launch/docs/code-issues/oversized-file-opencode-cli-spawn-resume.md`) and is
not part of this PR.
