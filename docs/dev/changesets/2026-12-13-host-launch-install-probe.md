# 2026-12-13 — Install and probe host launch scripts on the target

**Type:** Feature

An orchestrator can install a host's cached launch scripts into `~/.tddy/bin`
on that host and probe them there with a dry run that starts nothing, so a
script is proven on the actual host before any session depends on it.
`HostLaunchScript` gains `installed_sha256` (empty when this exact body was
never installed there) with `is_installed`; `HostRoster` installs through the
shared `ShellForHost` port — each body on its install command's stdin, made
executable — runs the start script's `--probe`, and records installed hashes
only when every write and the probe succeeded, then serves both operations
through `InstallHostLaunchScripts` / `ProbeHostLaunchScripts` RPCs, task
tools and the `tddy-tools` admission list. Installing for a host with no
cached scripts is `FAILED_PRECONDITION` and writes nothing; node 3 starts a
session through the installed scripts. No `docs/dev/todo/` entry is resolved
here — no entry names this work; the todo delta of the whole stack is empty.

Stack: `#host-launch` 2/5 (PR #1236, branch `feature/host-launch/install-probe`,
base `feature/host-launch/script-store`, predecessor #1235 frozen at
`474ca8db2`). Permanent state: [host-service.md](../../../packages/tddy-host-service/docs/host-service.md)
§ Hosts roster; product note:
[2026-12-13-host-launch-install-probe](../../ft/daemon/changelog/2026-12-13-host-launch-install-probe.md).

Validation (scoped, on the final tree): `cargo fmt --check` clean; `cargo
clippy -p` with `-D warnings` (incl. `--tests`) clean on all seven touched
packages. `tddy-host-roster` full suite green — lib 6/6 (incl. three new
`install_command` quoting tests), `host_launch_install_acceptance` 5/5,
`host_launch_install_roster_acceptance` 5/5, `host_launch_scripts_acceptance`
7/7, plus six untouched suites green. `tddy-tool-engine` full suite green —
lib 100/100 (incl. the fixed project-home allowed-tools list) plus all
integration suites. `tddy-host-service` full suite green — 21 suites, 313
passed, 0 failed (lib 223/223, `host_roster_rpc_acceptance` 10/10).
`tddy-daemon-rpc` covering targets green — `host_tools_acceptance` 14/14,
`project_home_session_tools_acceptance` 10/10. `tddy-tools` lib 125/125.
`tddy-daemon-rpc` full-package and combined multi-package runs could not link
on this machine: the linker (`ld.lld`) crashed with bus errors under parallel
load and the disk filled twice (this worktree's `target/debug` held 60+ GiB of
linked test executables; cleared twice per the worktree rule, 60+ GiB free
after). No test failure was observed anywhere — every executed suite is
green; full-repo green is CI's job. One W-stage gap was fixed in this stage:
`read_only.rs`'s project-home allowed-tools expectation and
`project_home_session_tools_acceptance.rs`'s offered-tools list missed the two
new tools (the catalog already served them); both lists now name eleven host
tools. One W-stage hardening: `install_command` single-quotes the script name
(`check_script_name` still allows spaces and metacharacters), with tilde
expansion preserved. File-length gate: `host_roster_wiring.rs` 624 → 629
(+5, still ≥ 500 — see the standing
[record](../../../packages/tddy-daemon/docs/code-issues/oversized-file-host-roster-wiring.md),
measurement history updated, split deferred); no other touched file crosses
500. No `code-issues` record is claimed or closed by this PR.
