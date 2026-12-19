# tddy unlocks a target's locked SSH key inside the start — PRD

**Date**: 2026-12-19
**PRD Type**: Bug Fix

## Affected Features

- [target-session-ssh-key.md](../target-session-ssh-key.md) — the key check, the refusal, the target agent
- [clone-ssh-passphrase.md](../clone-ssh-passphrase.md) — who is asked, and for how long
- [session-agent-roster.md](../session-agent-roster.md) — "A start has a deadline"
- [session-notifications.md](../session-notifications.md) — the pending-passphrase inbox item

## Summary

**Operator requirement (2026-12-19):** tddy loads a locked SSH key into the target's agent itself.
The operator never has to ssh to a host to run `ssh-add` — the only thing ever asked of a person is
the passphrase, through tddy's own prompt (Desktop / web), and the start carries on once it is
answered. No error text may suggest a manual `ssh-add`.

## Background

On 2026-12-18 an orchestrated start on the Coder workspace `remote-big` hung for ten minutes and
failed `the session start did not finish within 600s; no step was running`. The target's git key
`~/.ssh/id_ed25519` was locked. The start had raised a passphrase prompt that:

- waited 600 s — exactly the start deadline — so the deadline always won, and the start never
  failed with the readable refusal naming the key;
- was recorded nowhere: no start step, no log line, nothing in the orchestrator's start status;
- belonged to no session, so it never reached the inbox or a Desktop notification;
- ignored the start's cancel.

And every refusal tells the operator to `ssh-add <key> on the machine` — the opposite of the
requirement.

## Proposed Changes

### What's Changing

1. **The wait is a start step.** While a start waits for a passphrase it reports a `key_unlock`
   step saying what it waits on — `waiting for the passphrase of ~/.ssh/id_ed25519 on coder target
   remote-big`. The orchestrator's start status shows it, the New-session form lists it, and the
   daemon log records the prompt when it is raised. A deadline that expires during it names it.
2. **An agent tool's start asks where its owner looks.** The prompt of a start made by an agent tool
   belongs to the orchestrating session, so it shows in that session's inbox and as a Desktop
   notification, as a running session's prompt already does.
3. **An unanswered prompt fails the start naming the key, before the deadline.** The prompt lives
   at most until shortly before the start's deadline; unanswered, the start fails
   `FAILED_PRECONDITION` naming the key and the machine.
4. **A cancelled start stops waiting at once**, and its prompt is withdrawn: no longer answerable,
   and the inbox shows it *cancelled*. A start that hits its deadline withdraws it too. (A dashboard
   dialog already open stays until the prompt's own expiry — see
   `docs/dev/todo/2026-12-19-host-prompt-stream-does-not-retract-a-withdrawn-prompt.md`.)
5. **tddy starts the target's agent when it has none.** A locked key on a target with no ssh-agent
   is no longer refused unasked: tddy starts one at `~/.ssh/agent.sock` (a place it already looks),
   asks for the passphrase and loads the key there. A start that may not ask starts nothing.
6. **No refusal suggests `ssh-add`.** Every key refusal names the key and the machine and offers
   only what can be done from tddy: start again and answer tddy's passphrase prompt, give the key
   no passphrase, or Forward my SSH agent.

### What's Staying the Same

- The passphrase still travels only on `ssh-add`'s stdin through the transport; tddy keeps no copy.
- A start from the New-session form still waits up to two minutes; a running session's prompt ten.
- A session that forwards the operator's agent is still never checked.
- Resumes, the daemon's own git and the agent's own `git-ssh` keep their current prompting (the
  refusal texts change for them too).

## Impact Analysis

### Technical Impact

- `session.proto`: `StartPhase.Step` gains `STEP_KEY_UNLOCK`; `StartPhase` gains `detail`.
- `tddy-ssh-key`: `PromptWait::Within(Duration)`; a target agent is started when none answers;
  refusal texts rewritten.
- `tddy-host-service`: `HostPromptRegistry::withdraw`; the askpass endpoint withdraws a prompt
  nobody waits on any more.
- `tddy-agent-launch`: the start's key prompts go through a start-aware asker (step, log, cancel,
  deadline-bounded wait); the start's cancel and expiry reach `start_cli_harness`.
- `tddy-tool-engine`: the start ledger keeps a step's detail.
- `tddy-session-create-web`: the form lists the key-unlock step and its detail.

### User Impact

An orchestrated start on a target with a locked key now shows "waiting for the passphrase of …" and
puts the prompt in the orchestrator's inbox; once the operator answers, the start carries on. If
nobody answers it fails within the deadline naming the key — never with a manual-`ssh-add` remedy.

## Implementation Plan

One PR on `master` — see the changeset
[`docs/dev/1-WIP/2026-12-19-target-key-unlock-in-start.md`](../../../dev/1-WIP/2026-12-19-target-key-unlock-in-start.md).

## Acceptance Criteria

- [ ] An agent tool's start whose key nobody unlocks fails `FAILED_PRECONDITION` naming the key and
      the machine, before its deadline
- [ ] A start waiting on a passphrase reports the `key_unlock` step naming the key it waits on
- [ ] A start whose deadline expires during the wait names the `key_unlock` step and the key
- [ ] A cancelled start stops waiting at once, and its prompt is withdrawn (resolved cancelled)
- [ ] An agent tool's start ties its prompt to the orchestrating session; a form start to none
- [ ] An answered passphrase is loaded into the target's agent and the settle completes
- [ ] A target with no agent gets one started by tddy, and the answered key is loaded into it;
      a start that may not ask starts nothing
- [ ] No key refusal suggests `ssh-add`, and every one names the key
- [ ] The orchestrator's start status keeps the step's detail; the New-session form shows it

## References

### Affected Features (Complete List)

- [target-session-ssh-key.md](../target-session-ssh-key.md)
- [clone-ssh-passphrase.md](../clone-ssh-passphrase.md)
- [session-agent-roster.md](../session-agent-roster.md)
- [session-notifications.md](../session-notifications.md)

### Related Documentation

- Investigation n124 (remote-big start hang, 2026-12-18); work item n125
