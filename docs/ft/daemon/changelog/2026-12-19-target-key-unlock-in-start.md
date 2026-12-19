# 2026-12-19 — tddy unlocks a target's locked SSH key inside the start

- **The operator is only ever asked for the passphrase.** tddy loads a target's locked key into the
  target's agent itself, and starts an ssh-agent there when it has none; no refusal suggests running
  `ssh-add` by hand.
- **A start waiting on a passphrase says so.** It reports a `key_unlock` step naming the key and the
  machine — in the orchestrator's start status, the New-session form and the daemon log.
- **An agent tool's start asks in its orchestrator's inbox**, with a Desktop notification.
- **An unanswered prompt fails the start naming the key, before the deadline**; a cancelled start
  stops waiting at once and withdraws its prompt.

Feature docs: [target-session-ssh-key.md](../target-session-ssh-key.md#unlocking-a-locked-key),
[clone-ssh-passphrase.md](../clone-ssh-passphrase.md), [session-agent-roster.md](../session-agent-roster.md),
[session-notifications.md](../session-notifications.md). PR #1255.
