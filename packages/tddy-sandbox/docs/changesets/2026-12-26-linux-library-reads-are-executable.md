# 2026-12-26 — The Linux platform baseline grants its library directories executable

**Type:** Bug fix

`system_baseline_reads()` marks `/usr/lib`, `/lib`, `/lib64` and `/usr/lib64` `exec` on Linux. The cgroups
backend mounts a read without it `noexec`, where no dynamically linked program starts: its loader is in
those directories.

Cross-package entry: [the Linux jail suites run](../../../../docs/dev/changesets/2026-12-26-linux-jail-suites-run.md).
