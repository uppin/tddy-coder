# PRD: The supervisor may run /bin/sh on a supervised host

**Date**: 2026-12-10
**Type**: Bug fix (install / supervisor policy)

## Summary

Every relayed `/bin/sh -c` command the daemon asks `tddy-supervisor` to run as a session's OS user (the key loader's checks and loads) is refused on a fresh `sudo ./install --systemd` host: `supervisor.yaml`'s `exec_roots` name the install bin dir and the resolved `git`, `ssh-add` and `ssh-keygen` files, but never the resolved `/bin/sh` (dash on Raspberry Pi OS). Reinstalling does not repair an existing file, which install preserves verbatim.

## Acceptance criteria

- [ ] A fresh install renders the resolved `/bin/sh` file as an `exec_roots` entry, never its directory.
- [ ] Re-running install on an existing `supervisor.yaml` adds that entry once, idempotently; a file already naming it is unchanged.
- [ ] No other rendered policy changes; a host with no `/bin/sh` fails the render naming it.
