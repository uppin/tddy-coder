# PRD — An agent's GitHub calls and the work-queue git tools wait for a locked vault's passphrase

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#vault-prompt` 5/5 (stack `loopback-secret-transport`, position 5)

## Affected features

- [session-auth.md](../session-auth.md) § A token GitHub stops accepting — `acting_token` while the vault is locked
- [clone-ssh-passphrase.md](../clone-ssh-passphrase.md) § The daemon's own git — the work-queue tools
- [session-notifications.md](../session-notifications.md) — the running session's "Unlock vault" item
- [project-concept.md](../project-concept.md) — the work-queue git tools

## Summary

Node 3 makes a start ask. A **running** session reads the vault too: its agent's `github-token`
calls (PR reads, pushes through the API), the work-item git tools and the work-queue tools
(rebase, propagation, landing). A vault that closed idle, or one that was locked when the session
started, makes each of those fail — and the agent's `github-token` keeps repeating the refusal the
start pinned even after the vault opens. This node makes the interactive ones ask and wait, the way
the agent's own git asks for its SSH key.

## Proposed changes

- The agent's `github-token` call, the work-item git tools and the work-queue tools settle the vault
  before they read it: a locked vault raises a vault prompt for the session's owner, naming the
  session and the operation, waits up to ten minutes, and then proceeds or fails naming the vault and
  the daemon. A session that started with the vault locked recovers once it is unlocked.
- A resumed session settles the vault the same way before it resolves its account.
- **Background reads never ask**: the trunk watch, PR status, a schedule firing — they stay
  "unavailable" with today's reason.
- The work-queue tools' stack plumbing first moves out of the oversized `work_queue_tools.rs` (a
  mechanical move, no behaviour change), so the gate does not grow that file.
- End to end across hosts: a session started through this daemon on a peer whose vault is locked is
  unlocked from this daemon's UI, and its agent's later GitHub calls proceed.

## Acceptance criteria

- [ ] An agent's `github-token` call on a locked vault raises one prompt naming the session and waits
- [ ] After the unlock the call returns the token; a session started while locked recovers
- [ ] Cancel, decline or expiry fails the call naming the vault and the daemon
- [ ] A work-item git tool and a work-queue tool wait on the prompt and then proceed
- [ ] A resume on a locked vault asks before resolving its account
- [ ] The trunk watch, PR status and a schedule firing never raise a prompt
- [ ] A start forwarded to a peer with a locked vault is unlocked from the local UI, and its agent's GitHub calls proceed
- [ ] `work_queue_tools.rs` shrinks; no file grows past its recorded measurement
