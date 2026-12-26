# 2026-12-26 — Generic PTY Writer Types Nothing on Drop

**Type:** Bug Fix

The generic-PTY writer thread (`run_generic_pty_thread`) takes its writer through `tddy_pty::terminal_writer` — an owned, close-on-exec duplicate of the master's descriptor — instead of portable_pty's `take_writer`, which types a newline and an end-of-file character when it is dropped. Nothing in the jail needed those keys: a stop signals the jailed program (SIGTERM, then SIGKILL), an agent-mode jail serves until the host tears it down, and when the runner itself exits the kernel hangs the PTY master up. The keys only ever reached the jailed program as stray input.
