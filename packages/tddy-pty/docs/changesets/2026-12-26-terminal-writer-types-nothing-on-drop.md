# 2026-12-26 — Terminal Writer Types Nothing on Drop

**Type:** Bug Fix

`tddy_pty::terminal_writer` now writes through an owned, close-on-exec duplicate of the PTY master's descriptor (`F_DUPFD_CLOEXEC`, wrapped in a `std::fs::File`) instead of portable_pty's `take_writer`, whose writer types a newline and an end-of-file character when it is dropped. A master without a descriptor is an error. `PtyRuntime`'s stdin pump uses it, so ending a terminal's process never submits a half-typed line into a tmux session the tab's client was attached to — a tmux server reads its client's terminal itself, and used to take the two keys as the person's. A stop already sends SIGTERM and SIGKILL; no ending ever depended on the keys.

Scoped suite `./test -p tddy-pty`: `tests/terminal_writer.rs::a_dropped_writer_types_nothing_into_the_terminal` passes unchanged (it failed before, receiving `rm`, newline, end of file, `!`); the target-tmux acceptance test that exposed the bug passed 300 of 300 repeated runs under Bazel.
