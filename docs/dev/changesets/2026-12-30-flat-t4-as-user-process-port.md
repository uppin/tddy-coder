# 2026-12-30 — Running a program as another OS user behind tddy-spawn's interface

**Type:** Refactor

PR #1599 (`#flat-t4` 29) cuts the allowlist rows `P193` (`tddy-host-service`) and `P334`
(`tddy-session-split`), each an edge to `tddy-spawn`.

- `packages/tddy-spawn/api` holds the ports `UserProcesses` and `UserShells` and the values
  `UserRunOutput` and `SpawnedAsUser`. `BackendUserRunner` implements both ports.
- `tddy-host-service`'s readers take the port as a constructor argument. `HostServiceImpl::new` builds
  them over a refusing implementation, which `tddy-daemon` replaces before it serves.
- `tddy-session-split` holds `UserShells`, installed by `tddy-daemon`.
- `TddyToolchain` and its pure rule are `tddy-daemon-kernel-config`'s; the process reads stay in
  `tddy-spawn`, and `tddy-session-split` is handed the value.

## Decisions

- The port hides `SpawnBackendChoice`: a caller that saw it would also have to name the shell and the
  runner, which do I/O.
- The toolchain's reads are not the library's: a library does no I/O.
- Whether a toolchain binary exists is asked of the filesystem port.
- A Telegram start runs `gh` as the daemon forks it, also on a supervised host:
  [the follow-up](../todo/2026-12-30-as-user-process-port-follow-ups.md).

Durable reference: [`spawning-as-another-user.md`](../../../packages/tddy-spawn/docs/spawning-as-another-user.md),
[`host-tooling-probe.md`](../../../packages/tddy-host-service/docs/host-tooling-probe.md),
[`module-layout.md`](../../../packages/tddy-session-split/docs/module-layout.md).
