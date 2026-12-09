# PRD — The daemon's own fetch, push, worktree sync and add-project clone ask their caller for a locked key

**Date:** 2026-12-09
**Type:** Feature
**Streak:** `#key-unlock` 5/7
**Product area:** daemon
**Affected features:** [Cloning over SSH](../../ft/daemon/clone-ssh-passphrase.md) § Known limits,
worktree sync (Pull/Push), adding a project to a host, work-queue git tools

## Summary

Several git operations over SSH are run by the daemon itself, and today none of them can ask for a
key passphrase:

- the Pull and Push buttons on a worktree (`PullWorktree` / `PushWorktree`)
- adding a project to a host (`AddProjectToHost` / `CreateProject` clone)
- the work-queue git tools' fetch
- the fetches behind sync state

A locked key that is not in the agent makes them fail with `Permission denied (publickey)`, or wait
behind a missing terminal.

From this change on, each of them settles the key first:

- **Who is asked.** A **caller-initiated** operation asks the GitHub user whose token made the call.
  An agent tool's call asks the owner of the agent's session.
  - A start-time caller (the add-project dialog) waits 120 s.
  - A mid-session caller waits 10 minutes.
  - The prompt shows up in the inbox, named by the session and the operation, when it has a session.
- **How the key is loaded.** Into the OS user's agent, for the configured lifetime. The git itself
  then runs in batch mode.
- **With nobody to ask.** An operation with no caller to ask, such as a background fetch, does not
  prompt. It fails at once, naming the key, the host and the fix.

## Acceptance criteria

- [ ] `PushWorktree` with a locked key not in the agent asks the caller, with context
      `{session, Push}`. After the answer it loads the key with the lifetime and pushes in the same
      call.
- [ ] `PullWorktree` and sync-state fetches do the same, with context `Fetch`.
- [ ] `AddProjectToHost` and `CreateProject` clones ask the caller with context `AddProject` and a
      120 s wait. The clone runs as the OS user in batch mode.
- [ ] The work-queue git tools' fetch asks the owner of the agent's session (`Fetch`). With no
      resolvable owner it fails readably and raises no prompt.
- [ ] A background operation with no caller fails within seconds, naming the key and the fix, and
      raises no prompt.
- [ ] A usable key raises no prompt on any of these paths.
- [ ] Cancel or expiry fails the operation at once and readably.

## Out of scope

- The agent's own git (n4).
- Targets (n6, n7).
- Facilitator (`tddy-remote-git-repo`) transfers, which use no key.
