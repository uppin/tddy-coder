# 2026-12-13 — Cache host launch scripts on the roster

**Type:** Feature

An orchestrator can store a named bash launch script for a host on that host's
roster entry, read it back, and start from an embedded example for the host's
kind. `RosterRecord` gains a per-host script set (`HostLaunchScriptSet`: host
id plus `HostLaunchScript` rows of file name, exact body, SHA-256 of those
bytes and put time) persisted inline in `host-roster.yaml` by
`HostRosterStore`, so automatic entries carry scripts as well as manual ones.
`HostService` gains `PutHostLaunchScript`, `GetHostLaunchScripts` and
`GetHostLaunchScriptExample`, served through `RosterPort`, and the orchestrator
task tools expose the same three operations. The Coder and SSH examples are
embedded bash with a `--probe` check and `TAILOR-` markers; Daemon and VM kinds
answer an unsupported error, never a guessed script. Targets are not
contacted: no install, probe or session-start change. No `docs/dev/todo/`
entry is resolved here — the streak's batching entry stays open for n3.

Stack: `#host-launch` 1/5 (PR #1235, branch `feature/host-launch/script-store`,
base `master`). Permanent state: [host-service.md](../../../packages/tddy-host-service/docs/host-service.md)
§ Hosts roster; product note:
[2026-12-13-host-launch-script-store](../../ft/daemon/changelog/2026-12-13-host-launch-script-store.md).

Validation: per-target scoped suites green on the final tree —
`tddy-host-roster` 7/7 acceptance + 3/3 lib, `tddy-host-service` 8/8 RPC
acceptance + 223/223 lib, `tddy-tool-engine` full suite green,
`tddy-daemon-rpc` 11/11 host-tools acceptance + 94/94 lib, `tddy-service`
112/112 lib; `project_home_session_tools_acceptance` 9/10 with one
pre-existing environmental failure
(`a_project_home_session_starts_a_claude_cli_session_on_the_model_it_names`:
`tddy-tools` binary absent from the test environment — code path untouched by
this change, fails identically on the base). `cargo fmt --check` and `cargo
clippy` with `-D warnings` clean on all five packages. A combined `./test`
run could not link while /mnt/data was 100% full (environmental; recovered
by clearing this worktree's own `target/debug/incremental`). No file crossed
the 500-production-line budget; no `code-issues` record names a touched
file.
