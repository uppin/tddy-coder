# Changeset: a minted conversation is minted as the session's user

**Status:** 🚧 In Progress
**Type:** Bug fix
**Affected packages:** `tddy-agent-launch`
**Snapshot mode:** full

## Summary

On a supervised host (`tddy-supervisor` runs `tddy-daemon` as its own unprivileged account), a
Cursor start fails before its agent exists:

> cursor could not mint its conversation with cursor-create-chat:
> `/home/mantas/.local/bin/agent create-chat` could not be run in <worktree>: Permission denied (os error 13)

`start_conversation` minted a chat on this host by spawning the agent's binary **inside the daemon
process**, as the daemon's account. That account cannot search the user's 0700 home, so the exec
failed with `EACCES`. Even if it could, the chat would have been created under the wrong identity.
On a supervised host, every process run for a user session is the supervisor's to spawn, as that
user.

## Fix

- `ConversationStart::as_user` is the session OS user's shell on this host
  (`supervised_shell_for_user`): `Some` when supervised and the user is not the daemon's own. A
  minted conversation is then minted through it, which relays to the supervisor (`OsUserShell` →
  `exec_relayed`):
  - `cd '<worktree>' && exec env -i HOME="$HOME" … '<resolved binary>' 'create-chat'`
  - The resolved binary was already found as the user (`command -v` through the same shell).
- All five local mint call sites pass it: the host start and resume, and the sandboxed start and
  resume. The new-agent-tab path has no OS user to hand yet and is recorded as a TODO.

## Acceptance

- [ ] A start on this host with a user shell mints through it, and the daemon spawns nothing itself
- [ ] The mint runs in the worktree, by the resolved absolute binary
- [ ] The mint sees the user's HOME, never the daemon's
- [ ] The existing mint tests (in-process for the daemon's own user, on a target) stay green
