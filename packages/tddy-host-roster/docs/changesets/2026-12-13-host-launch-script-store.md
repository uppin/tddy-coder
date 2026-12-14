# 2026-12-13 — Host launch script model, store and examples

**Type:** Feature

`RosterRecord` carries a `launch_scripts` list of `HostLaunchScriptSet` rows
(host id plus `HostLaunchScript` values: target file name, exact body, SHA-256
of those bytes, put time), persisted inline in `host-roster.yaml`.
`HostRosterStore::put_launch_script` replaces any script of the same name and
refuses names that are not plain file names; `launch_scripts` reads a host's
set, empty when none were put. `HostRoster` exposes put, get and example over
the caller's roster (unknown hosts stay unknown), and `RosterPort` serves the
three RPCs in proto types. `examples.rs` ships the Coder and SSH bash examples
with `TAILOR-` markers; Daemon and VM kinds are an error, never a guessed
script. Covered by `tests/host_launch_scripts_acceptance.rs` (hash of exact
bytes, restart round-trip, replace-by-name, name refusal, example contents).

Cross-package record:
[`2026-12-13-host-launch-script-store`](../../../../docs/dev/changesets/2026-12-13-host-launch-script-store.md).
