# 2026-12-30 — Running a program as another OS user behind an interface

**Type:** Refactor

`tddy-spawn/api` holds the `UserProcesses` and `UserShells` ports, which `BackendUserRunner`
implements. `toolchain` keeps the process reads; the `TddyToolchain` value is `tddy-daemon-kernel-config`'s.

[Cross-package entry](../../../../docs/dev/changesets/2026-12-30-flat-t4-as-user-process-port.md).
