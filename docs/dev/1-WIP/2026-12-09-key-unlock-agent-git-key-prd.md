# PRD — An agent's git over SSH waits for its operator to unlock a locked key

**Date:** 2026-12-09
**Type:** Feature
**Streak:** `#key-unlock` 4/7
**Product area:** daemon, coder
**Affected features:** [Cloning over SSH](../../ft/daemon/clone-ssh-passphrase.md), agent tools (`tddy-tools`), session notifications

## Summary

A coding agent runs `git fetch`, `git pull` or `git push` in its worktree on the daemon host. When
the forge key has a passphrase and is not in the agent, that git fails today with
`Permission denied (publickey)`, or hangs on a terminal that does not exist. The operator learns of
it only from the agent's transcript.

From this change on, a daemon-launched agent's git reaches ssh through `tddy-tools git-ssh`. Before
ssh runs, the wrapper asks the session's daemon to make sure the key for that host is usable. If
the key is locked, the daemon asks the session's owner:

- the prompt names the session and the push or fetch
- it appears in their inbox and as a Desktop notification
- it waits up to 10 minutes

The daemon then loads the key into the OS user's agent for the configured lifetime. Meanwhile the
wrapper prints one line to stderr once the host has not answered within a short grace:
`tddy: waiting for the session's owner to unlock the SSH key for <host> (see the session's inbox)`.
A key that is already usable answers inside the grace, so a routine git command prints nothing. The
request is unary, so the wrapper knows only the host it asked about, not the owner or the key.
After that, ssh runs in batch mode through the agent.

The agent learns only the outcome. No passphrase and no answerable token ever reaches its
processes. A cancelled or expired prompt fails the git at once, with a message naming the key and
the fix.

## Acceptance criteria

- [x] A daemon-launched local agent's environment has `GIT_SSH_COMMAND` pointing at the wrapper.
      It has no `SSH_ASKPASS`, and no askpass URL or token.
- [x] `git push` over SSH with a locked key not in the agent blocks. The owner gets a 10-minute
    prompt, with context `{session, AgentGit}`, visible in their inbox. On the answer the key is
      loaded with the lifetime and the push completes.
- [x] While it waits past the grace, stderr carries exactly one waiting line, and the session shows
      the pending passphrase notification (n2's). A key that answers inside the grace prints
      nothing.
- [x] Cancel or expiry fails the git at once, naming the key and saying how to retry. No secret is
      in the output.
- [x] A key that is already usable runs ssh with no daemon prompt and no added latency beyond the
      check.
- [x] An HTTPS remote never invokes the wrapper.
- [x] The wrapper's request travels over the session's own toolcall channel. Its response never
      holds a passphrase, and an agent can neither answer nor read the prompt (n3).
- [x] With no session to ask (no pointer or socket), the wrapper fails readably and never prompts.

The acceptance tests above are in `packages/tddy-agent-launch/tests/agent_git_ssh_acceptance.rs`,
`packages/tddy-tools/tests/git_ssh_unit.rs` and `packages/tddy-tools-cli/tests/git_ssh_cli.rs`;
all fifteen pass (see the changeset's Validation results).

## Out of scope

- Target sessions' agents. That is n7.
- The daemon's own fetch and push. That is n5.
- `core.sshCommand` set in a user's git config is overridden by `GIT_SSH_COMMAND`. This is
  documented, not detected.
