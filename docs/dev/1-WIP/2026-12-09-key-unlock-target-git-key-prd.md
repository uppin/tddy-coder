# PRD — A target agent's git, and an agent-tool start or resume, ask the session's owner through the inbox

**Date:** 2026-12-09
**Type:** Feature
**Streak:** `#key-unlock` 7/7
**Product area:** daemon
**Affected features:** [A target session's git key](../../ft/daemon/target-session-ssh-key.md), orchestrator-started sessions

## Summary

Two gaps remain on targets.

**Mid-session git.** A target session's key is checked and loaded only at start and resume. When
the target's agent later loses the key, the agent's `git push` on the target fails. This happens
when its lifetime ends, when the target restarts its agent, or when someone runs `ssh-add -D`.

**Agent-tool starts.** When an orchestrator starts or resumes a session through a tool, the key is
never asked for. The start fails fast, because when #1104 shipped there was nowhere the owner would
see a prompt. Node 2 provides that place.

From this change on:

- **A target agent's git reaches ssh through `tddy-tools git-ssh`**, the same wrapper n4 gives
  local agents. On a target it asks the session's daemon through the session's remote tool
  channel. The daemon settles the key **on the target**, as #1104 does at start:
  - it asks the owner with context `{session, AgentGit}` and a 10-minute wait
  - it runs `ssh-add -t <lifetime>` on the target, with the passphrase on stdin
  - then the agent's ssh runs in batch mode through the target's agent
- **An agent-tool start or resume asks the owner** of the orchestrator's session instead of
  failing fast. It waits 10 minutes, the prompt shows in the owner's inbox and Desktop
  notification, and the start shows the "awaiting passphrase" notice the orchestrator watches.

`docs/ft/daemon/target-session-ssh-key.md` is brought up to date. It still describes the
`#target-key` nodes as in flight.

## Acceptance criteria

- [ ] A target agent's environment routes git's ssh through the wrapper. No askpass and no token
      are on the target.
- [ ] A target agent's `git push`, with the key gone from the target's agent, asks the owner
      (`AgentGit`, 10 min). It loads the key on the target with the lifetime and the push completes.
- [ ] A forwarded-agent session's wrapper does not ask. Forwarding still skips the check.
- [ ] An agent-tool start with a locked target key asks the owner of the orchestrator's session
      through the inbox (`Clone` or `TargetConnection`, 10 min) and proceeds when it is answered.
- [ ] An agent-tool **resume** does the same. This is gated on the `opencode_cli_spawn/resume.rs`
      split landing.
- [ ] Cancel or expiry fails at once and readably, and the orchestrator sees the failure as the
      start's error.
- [ ] The target doc reflects the merged `#target-key` behaviour and this change.

## Out of scope

- Coder workspaces' own auth.
- HTTPS remotes.
- Starting an agent on a target. tddy never starts one.
