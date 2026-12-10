# PRD: As-user probes are brokered through the supervisor on supervised hosts

**Date**: 2026-12-10
**Type**: Bug fix (host service, cli sessions, daemon)

## Summary

Host listing and tooling probes run programs as another OS user by forking and setuid-ing in-process — impossible for the unprivileged supervised daemon, so on that deployment every probe of another user fails (`CannotBecomeUser`) and hosts cannot be listed. The deployment decision recorded since 2026-09-06 — the supervisor brokers the spawn — is now taken: these call sites run through the supervisor's brokered spawn when supervised, directly when not.

## Acceptance criteria

- [ ] Under a supervisor backend, host-tooling probes, private-key listing/reading, `gh` probes, SSH-config derived hosts and tmux listing/running execute via the supervisor and return their output; as the daemon's own user they use n2's local route.
- [ ] Unsupervised behaviour is byte-for-byte the existing direct path; a refusing supervisor fails the probe readably — never a silent local downgrade.
