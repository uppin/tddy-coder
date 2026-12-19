# 2026-12-18 — Relayed shell I/O: stderr socket, stdin half-close, and per-user PATH
**Type:** Feature

`SpawnRelayedRequest` carries an optional `stderr_socket` (wire field 8): validated with `connect_to_callers_socket` before the fork under the same `lstat` + `SO_PEERCRED` caller-ownership gate as `relay_socket`, refused with the opaque denial before anything is spawned. `relay::pump_with_stderr` copies child stderr to that socket (shutdown on EOF) and keeps `pump` delegating with `None` for the log-stderr path. Caller stdin half-close closes the child's stdin without invoking `on_caller_gone`; full peer hangup still stops the child. Covered by `tests/relayed_io.rs` (2/2) — half-close completion with separated streams, and symlink/relative `stderr_socket` denial without spawning.
