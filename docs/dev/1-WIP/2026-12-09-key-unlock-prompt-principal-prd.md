# PRD — An agent's token can neither read nor answer its operator's host prompts

**Date:** 2026-12-09
**Type:** Security fix
**Streak:** `#key-unlock` 3/7 (standalone)
**Product area:** daemon
**Affected features:** [Loading a key into a host's ssh-agent](../../ft/web/hosts-screen-add-key.md),
[Cloning over SSH](../../ft/daemon/clone-ssh-passphrase.md), remote desktop credentials

## Summary

A host prompt belongs to the GitHub user whose session raised it. Today, though, "the GitHub user"
is read from whatever token is presented. Every agent the daemon starts holds a token minted for
its operator's own login, marked `TokenPrincipal::Agent`. So an agent can call
`StreamHostPrompts` and see its operator's prompts, including the key paths they name. It can also
call `AnswerHostPrompt` and spend the prompt's one answer with a passphrase of its own choosing,
which denies the real one and feeds ssh a value the agent picked. It cannot read the operator's
passphrase, because the browser encrypts it, but the requirement is that an agent must never read
**or set** it.

From this change on:

- `StreamHostPrompts` refuses a token whose principal is an agent or a relay. So do
  `AnswerHostPrompt` and `AddHostKey`, which would raise a prompt in the operator's name.
- An agent's answer is refused the way an unknown prompt is, and the prompt keeps its unspent
  answer for the operator.
- The rule holds on whichever host serves the call, including a peer reached through forwarding.

## Acceptance criteria

- [ ] `StreamHostPrompts` with an agent-principal token is `PERMISSION_DENIED` and streams nothing.
- [ ] `AnswerHostPrompt` with an agent-principal token is refused. The prompt stays answerable by
      its operator.
- [ ] `AddHostKey` with an agent-principal token is refused before any prompt is raised.
- [ ] A relay-principal token is refused the same way.
- [ ] An operator's own (browser) token behaves exactly as before.
- [ ] A call forwarded to a peer is refused by the peer on the same grounds.

## Out of scope

The other RPCs agents call. This change covers only the prompt surface.
