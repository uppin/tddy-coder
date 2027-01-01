# 2026-12-31 — The session host is given its session files

**Type:** Refactor (#1664, `#flat-t4` n64b)

- `tddy-session-lifecycle` names `tddy-session-files:api` only. Allowlist row P305 is cut.
- New port `HostSessionFilesSource` (`tddy-session-files/api`), implemented by `SessionFilesOnHost`.
  `DaemonSessionHost::with_session_files` takes the place of `with_artifact_manifests`; the daemon's
  runtime installs it.
- A host with no session files refuses, by name, what needs them.
- The rules the host and the split start call (`context_globs`, the session's context agent, the default
  staging base, the attachment prompt lines) moved to the crates that use them.
- The suites that read or write real session files moved to `tddy-session-files/whole/wiring-tests` and
  `tddy-daemon-rpc/whole/worktree-tests`.
- No behaviour of the daemon changes.
