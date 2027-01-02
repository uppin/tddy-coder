# 2027-01-02 — Agent launch is given what settles an SSH key

**Type:** Refactor (#1740, `#flat-t4` 75b)

- `LaunchSessions`, `SessionSshKeyHandler`, `TargetSshKeyHandler` and `OwnSessionSshKeyDeps` hold a
  `key_settler: Arc<dyn KeySettler>`; `settle_the_connection_key` takes it as its first argument.
- The crate names `tddy-ssh-key/api` and `tddy-ssh-key/login-run`, not the implementation (allowlist row P31 is cut).
- `start_key_unlock_acceptance` and the four `target_*` key suites are in `whole/wiring-tests`.
