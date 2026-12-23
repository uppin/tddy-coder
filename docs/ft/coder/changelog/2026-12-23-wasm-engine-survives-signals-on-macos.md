# 2026-12-23 — The WASM runtime no longer aborts the process on macOS

- **A possible crash of the daemon, Tddy Desktop and `tddy-coder` on macOS is fixed.** The WASM runtime behind extension grammars and extension commands
  (wasmtime) handled guest faults on a thread of its own, and that thread aborted the **whole process** when a signal reached it
  (`mach_msg failed with 268451845`). A process that reaps child processes receives such signals — a language server's exit is one — so a session that had loaded
  an extension could die at random, rarely and under load. The runtime now handles guest faults with signal handlers, as it does on every other platform;
  nothing changes off macOS.
- Trade-off: macOS crash handlers that rely on Mach-port forwarding of non-guest faults (breakpad) no longer see them from the WASM runtime. None is installed by
  the daemon or Tddy Desktop.
