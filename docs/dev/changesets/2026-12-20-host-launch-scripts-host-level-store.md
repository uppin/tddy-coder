# 2026-12-20 — launch scripts are cached per host, so every start on the host takes the one call

**Type:** Bug Fix

**Problem.** A start or resume on a Coder or SSH target took the one-call path through the
host's installed `~/.tddy/bin/tddy-start-session` only if a launch script was cached in the
**starting session's own** `sessions/<id>/host-roster.yaml`. But `PutHostLaunchScript` /
`InstallHostLaunchScripts` cache the script in the roster of the **home session that called them**.
A newly started child session has no roster file, so every start fell to the many-call path and
logged nothing about it. On 2026-12-20 a start on the Coder workspace `remote-big`, whose script was
installed and probed, made 28 remote calls of about 7 s each. Worktree scripts were read from the
same wrong directory, and a roster that could not be read or parsed fell back silently.

**Decision (operator, 2026-12-20): a host-level store, no migration.** Launch scripts belong to a
host, so they move to one file per tddy home, `<tddy home>/hosts/launch-scripts.yaml`. Rejected:
reading the caller's (orchestrator's) roster, which is still a per-caller cache, and reading the
project's `home_session_id` roster, which did not hold the script in the 2026-12-20 case.
**Copies an older version cached in a session's `host-roster.yaml` are not read; the operator
re-runs `PutHostLaunchScript` + `InstallHostLaunchScripts` once per host** (and
`PutHostWorktreeLaunchScript` per host and repository). Until then those hosts start on the
many-call path, as an untailored host does.

- **`tddy-host-roster`**: new `launch_script_store` module (`LaunchScriptStore`,
  `LaunchScriptRecord`, `LAUNCH_SCRIPTS_FILE`). `RosterRecord` loses `launch_scripts` and
  `worktree_scripts` (old keys are carried through `extra`, unread). `HostRosterStore` loses its
  launch-script methods. `HostRosterDeps` gains `launch_scripts`. Put, get, install and the
  worktree put and get keep their API and their roster-membership check, under the caller's tddy home.
- **`tddy-agent-launch`**: `gate_for_launch`, `cached_script_for_launch` and
  `worktree_scripts_for_launch` read the store under the tddy home and return a `Result`. A store that
  cannot be read fails the start (`FAILED_PRECONDITION`, naming the file). The gate's decision is
  logged at INFO with the session and host id. `tddy_home_of_session_dir` derives a resume's tddy home
  and refuses any other session-dir shape. With `legacy_connect` set, the store is not read.
- **`tddy-daemon`**: the roster wiring constructs the store.
- **Tests**: `tddy-session-lifecycle/tests/host_launch_one_call_start_acceptance.rs` covers the
  whole flow: a home session puts and installs a script, and a child started on the host runs it once,
  framed with its own manifest, with no many-call launch. Also the gate unit tests, and the
  `tddy-host-roster` acceptance suites retargeted to the host-level file (file location, corrupt
  file errors, old per-session keys carried but not read).
- **Not in scope**: starting the hook-log follower right after the PTY spawn (a different seam);
  folding the tooling resolve and shim install into the manifest; the resume's inherited
  `find_registered_project(..).ok()` read of the repository URL.
- **Oversized files**: six already over-budget files grew; the operator deferred the splits —
  [2026-12-20-oversized-files-grown-by-host-launch-store.md](../todo/2026-12-20-oversized-files-grown-by-host-launch-store.md).
