# PRD — The daemon's ssh to a target asks for a locked connection key

**Date:** 2026-12-09
**Type:** Feature
**Streak:** `#key-unlock` 6/7
**Product area:** daemon
**Affected features:** [A target session's git key](../../ft/daemon/target-session-ssh-key.md), plain-ssh targets (`tddy-remote-shell` `SshShell`)

## Summary

The daemon reaches a plain-ssh target with `ssh -o BatchMode=yes <alias>`. Some targets are reached
with a key the daemon host's agent does not hold, and whose passphrase is not in the agent. Every
start, resume and reconnect to such a target fails at once with `Permission denied (publickey)`.
That happens before the target's own git key is even looked at.

From this change on, before the daemon opens a plain-ssh target for a session, it checks the
connection identity for the alias **on the daemon host**: `ssh -G <alias>`, as the session's OS
user.

If that key is locked and not in the agent:

- The session's owner is asked, with context `{session, TargetConnection}`.
  - A form start or resume waits 120 s.
  - A reconnect during a running session waits 10 minutes.
- The daemon loads the key into the OS user's agent with the configured lifetime.
- The daemon then connects, still in batch mode.

Starts that the current rules make fail fast (agent-tool starts) still fail fast, naming the key.
Changing that belongs to n7. Coder targets authenticate through `coder` and are not affected.

## Acceptance criteria

- [ ] A form start to a plain-ssh target whose connection key is locked asks the owner once
      (`TargetConnection`, 120 s). It loads the key with the lifetime, then the start proceeds to the
      target-side git key check.
- [ ] A reconnect while the session runs asks with the 10-minute wait.
- [ ] An agent-tool start fails fast, naming the key, the alias and the fix. No prompt is raised.
- [ ] A connection key already in the agent, or one with no passphrase, raises no prompt.
- [ ] A Coder target is never checked.
- [ ] `ssh` to the target keeps `BatchMode=yes`. The passphrase reaches no ssh process.

## Out of scope

- The target's own git key and the agent-tool start policy (n7).
- Host-key trust, which is unchanged: `known_hosts` must already hold the target.
