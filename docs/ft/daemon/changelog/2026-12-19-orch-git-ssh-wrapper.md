# 2026-12-19 — Orchestrated workers and local sessions can fetch and push over SSH

Orchestrated workers and every local CLI session, whatever its agent, settle the SSH key for git through `tddy-tools git-ssh`: the session's owner is asked in their inbox when the key is locked, and ssh runs with the agent the key was loaded into, even where the agent's environment has no `SSH_AUTH_SOCK`. A target's `tddy-tools` shim hands `git-ssh` to the real binary on the target ([#1243](https://github.com/uppin/tddy-coder/pull/1243)).

- Updated [Cloning over SSH](../clone-ssh-passphrase.md) and [A target session's git key](../target-session-ssh-key.md).
