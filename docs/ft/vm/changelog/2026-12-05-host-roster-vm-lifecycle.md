# 2026-12-05 — A local VM host starts and stops as a task and keeps its state across daemon restarts

A VM of the daemon's VM library is a host (`<parent>/vm/<name>`, derived kind `vm`) with a
lifecycle of start and stop only. Start and stop run as kept, `host`-labelled tasks whose
logs carry the boot progress and, on a failed boot, the qemu stderr tail; stop ends when the
qemu process has exited. A run record written at boot lets a daemon restart restore a
still-running VM as running and stoppable, and reads a VM whose qemu has gone as stopped.
