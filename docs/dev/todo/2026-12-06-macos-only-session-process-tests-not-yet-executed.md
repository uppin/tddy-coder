# 2026-12-06 — macOS-only session-process tests have not yet been executed

**Found:** 2026-12-06, at #1168's (`#bounds` n17) wrap.
**Blocks:** nothing — the two tests are cfg-gated to macOS and CI is Linux-only, so nothing can run
them today.

## What is not yet executed

- `tddy-metrics-store` (its `whole` package)
  `tests/session_process_metrics.rs::a_session_with_a_process_the_daemon_may_not_inspect_records_nothing`
  — a session rooted at pid 1 (launchd, root's) records nothing while a live session still records.
  The equivalent `tddy-metrics` unit, `process_tree.rs::reading_a_process_of_another_user_is_permission_denied`,
  **passed on the Mac** before that session was killed (process_tree 10/11 there; the 11th was the
  `/bin/cat` fixture, since fixed and green on Linux).
- The macOS paths of `process_tree` generally (libproc `proc_pid_rusage` / `proc_pidinfo` /
  `proc_listchildpids`) were green on the Mac mid-green; the store's macOS-gated test never ran
  anywhere: CI runs Linux only, and the Mac session died before any store test ran.

## What closes it

One macOS session runs, scoped:

```bash
./dev cargo test -p tddy-metrics-store-whole --test session_process_metrics
./dev cargo test -p tddy-metrics --test process_tree
```

(or a macOS CI runner, if one is ever added). Then delete this record. Do **not** change the tests'
`#[cfg(target_os = "macos")]` gate or weaken them — orchestrator decision 2026-12-06 (option (a):
wrap now, defer the execution; local Mac builds are paused by the operator and holding would block
indefinitely).
