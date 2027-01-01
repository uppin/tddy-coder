# 2027-01-01 — The RPC families are given the user directories

**Type:** Refactor (#1685, `#flat-t4` 83a)

- The RPC handlers of `tddy-daemon-rpc` resolve a user's sessions base, projects directory and repos base through the `UserDirs`
  port of `tddy-daemon-kernel/api`, which `DaemonSessionHost::user_dirs()` hands them.
- The crate names everything else it takes from the kernel where it is defined: the kernel's interface, its config library and its
  privilege library. It no longer depends on `tddy-daemon-kernel`.
- `tddy-session-lifecycle` takes `tddy-daemon-kernel/api` as a dependency, and the two `whole/` parts that compile
  `tddy-daemon-rpc/tests/support` take the config library.
- Allowlist row P131 is cut. No function, type, module or test file changes place, and no behaviour changes.
