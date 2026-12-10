# 2026-12-10 — Same-user OS-user shell commands run without the supervisor
**Type:** Fix

`OsUserShell` runs commands whose OS user is this process's own user locally under either spawn backend: the same-user verdict is `plan_privilege_change`'s (`PrivilegeChange::None`), the one the session spawner already uses. A key check or load for a session of the daemon's own user no longer relays through `tddy-supervisor` — where it died on the supervisor socket's permissions — and keeps the forked path's stderr. Another user's commands still relay and still fail readably when the supervisor refuses. Tests: `a_same_user_shell_under_a_supervisor_backend_runs_without_the_supervisor` and `an_other_user_shell_under_a_supervisor_backend_still_relays` in `packages/tddy-spawn/tests/os_user_shell.rs`.
