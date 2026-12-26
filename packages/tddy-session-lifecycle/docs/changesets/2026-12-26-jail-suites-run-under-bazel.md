# 2026-12-26 — The jail suites run where a jail can be built

**Type:** Fix

The suites that start a real jail are Bazel targets tagged `cgroups` and `seatbelt`, and their target delivers
`tddy-sandbox-runner`. `sandbox_start_refusal_acceptance` (hermetic) holds the refusal of a sandboxed start on a
host without a jail backend. The shell tab's refusal of a write outside its grants is ignored on Linux, which does
not confine writes.

Cross-package entry: [the Linux jail suites run](../../../../docs/dev/changesets/2026-12-26-linux-jail-suites-run.md).
