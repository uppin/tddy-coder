# PRD — A locked key is loaded into the OS user's agent, for a set lifetime, before the start clone

**Date:** 2026-12-09
**Type:** Feature change
**Streak:** `#key-unlock` 1/7
**Product area:** daemon
**Affected features:** [Cloning over SSH](../../ft/daemon/clone-ssh-passphrase.md),
[A target session's git key](../../ft/daemon/target-session-ssh-key.md)

## Summary

Today a start clone that meets a protected key asks the operator for its passphrase, and the
daemon hands the plaintext back to ssh through `tddy-askpass`. ssh then adds the key to the
agent with no lifetime (`AddKeysToAgent=yes`). This change does it the other way round.

Before the clone, the daemon checks whether the OS user can already use the git host's key: the
key opens without a passphrase, or its fingerprint is in the agent. If it cannot, the daemon asks
the operator. It then loads the key into that user's ssh-agent with `ssh-add -t <lifetime>`, run
as the OS user, with the passphrase written only to `ssh-add`'s stdin. Only after that does the
clone run, in batch mode.

The plaintext never reaches the clone's ssh or git, and no askpass token sits in any process
environment. Target sessions get the same lifetime.

This is the shared mechanism every later `#key-unlock` node uses. It lands with a real caller, the
start clone, and makes the existing target loading honour the same lifetime.

## Proposed changes

- **One key loader for host and target.** A new crate, `tddy-ssh-key`, owns the loader:
  - the identity check: `ssh -G <host>` names the identity files; a key either opens with
    `ssh-keygen -y -P ''` or its fingerprint is in the agent
  - the operator prompt, with up to three tries
  - the load: `ssh-add -t`, with the passphrase on stdin

  It runs over any `RemoteShell`. On a target that is the target's shell. On the daemon host it is a
  new **OS-user shell**, which runs commands as the session's OS user through the spawn backend the
  clone already uses: the forked worker, or the supervisor's relayed spawn. The code now in
  `tddy-agent-launch`'s `target_git_key` and `target_key_passphrase` moves there through the
  restructure engine and is generalised.
- **Lifetime.** There is a new `daemon.yaml` setting, `ssh_keys.agent_lifetime`, default `8h`.
  Every load passes `-t <seconds>`.
- **Prompt wait.** A prompt carries its own wait:
  - `AtStart` is 120 s, today's lifetime. Every caller in this PR uses it.
  - `MidSession` is 10 min, for the later nodes.
- **Prompt context.** A prompt carries the session it is for and the operation that needs the key
  (clone, fetch, push, worktree sync, add-project, agent git, target connection). It is carried in
  Rust here; showing it is node 2's.
- **The start clone migrates.**
  - It settles the key first, then clones with `BatchMode=yes`.
  - `CloneSshEnv` no longer sets `SSH_ASKPASS`, `SSH_ASKPASS_REQUIRE`, `TDDY_ASKPASS_URL` or
    `TDDY_ASKPASS_TOKEN`.
  - The loopback askpass route (`AskpassService/Prompt`), `CloneGrants` and `register_clone` are
    removed.
- **`tddy-askpass` is repurposed.** It is now `ssh-add`'s stdin askpass: it prints the one line it
  reads from stdin and relays ssh's question to stderr. It opens no network connection, and the
  host side writes no helper script.

## What stays the same

- Who is asked: only the GitHub user whose session it is.
- The prompt channel: the RSA-OAEP answer and the pinned host key.
- The OpenSSH and agent requirements.
- With no agent reachable, the daemon fails readably and starts no agent.
- A facilitator clone involves no key.
- An HTTPS remote is never asked about.
- A forwarded agent skips the check on targets.

## Impact

- **Security:** no plaintext and no answerable token is handed to ssh, git or anything they spawn.
- **Operator:** a key stays loaded for the configured lifetime instead of until the agent
  restarts.
- **Deploy:** supervised hosts need `ssh-add`, `ssh-keygen` and `tddy-askpass` under
  `exec_roots`. The templates are updated.

## Acceptance criteria

- [ ] A start clone over SSH with a protected key not in the agent asks the operator once (subject
      names the key), loads the key with `ssh-add -t <agent_lifetime seconds>` as the OS user, then
      clones in the same attempt.
- [ ] The clone's git/ssh environment carries no `SSH_ASKPASS`, `SSH_ASKPASS_REQUIRE`,
      `TDDY_ASKPASS_URL` or `TDDY_ASKPASS_TOKEN`, and its ssh runs with `BatchMode=yes`.
- [ ] A key with no passphrase, or already in the agent, is cloned without any prompt.
- [ ] A wrong passphrase is asked again, saying so, up to three times; the third failure fails the start
      naming the key; the passphrase is in no log, error or response.
- [ ] An unanswered `AtStart` prompt expires after 120 s and fails the start readably; a `MidSession`
      prompt is issued with a 10-minute expiry.
- [ ] No reachable agent fails the start without a prompt, naming the missing agent.
- [ ] `ssh_keys.agent_lifetime` parses durations (`8h`, `30m`), defaults to 8 h, and reaches target
      loads too (`ssh-add -t` on the target).
- [ ] `tddy-askpass` prints its stdin line, relays its argument to stderr, and opens no connection.
- [ ] The loopback askpass listener is no longer bound by the daemon.

## Out of scope

- Every caller other than the start clone and the existing target start/resume: nodes 4–7.
- Showing the prompt anywhere new: node 2.
- Storing a passphrase.
- Starting an agent.
