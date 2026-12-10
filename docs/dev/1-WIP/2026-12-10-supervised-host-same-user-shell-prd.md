# PRD: Same-user OS-user shell commands run without the supervisor

**Date**: 2026-12-10
**Type**: Bug fix (spawn)

## Summary

On a supervised host, a key check or load for a session whose OS user **is** the daemon's own user still relays through `tddy-supervisor` and dies with `Permission denied (os error 13)` on its socket — privilege the daemon already has (none is needed) is being brokered, and the brokering is what fails. Same-user commands should run directly, exactly as the session spawner already treats a same-user child.

## Acceptance criteria

- [ ] `OsUserShell` with a supervisor backend and `os_user` equal to the daemon's own user executes locally (forked path, full stderr), never dialling the supervisor.
- [ ] Another user's commands still relay through the supervisor; an unsupervised host is unchanged.
