# Changeset: host-launch-scripts-host-level-store

**Type:** Fix

PRD (behaviour restored): [`docs/ft/daemon/changelog/2026-12-13-host-launch-one-call-start.md`](../../ft/daemon/changelog/2026-12-13-host-launch-one-call-start.md)

## Problem (State A)

A start or resume on a Coder or SSH target took the one-call path through the host's installed
`~/.tddy/bin/tddy-start-session` only if a launch script was cached in the **starting session's own**
`sessions/<id>/host-roster.yaml`
(`launch_manifest::gate_for_launch`, called from `opencode_cli_spawn.rs` and
`opencode_cli_spawn/resume.rs`). But `PutHostLaunchScript` / `InstallHostLaunchScripts` cache the
script, and record its installed hash, in the roster of the **home session that called them**
(`HostRoster::put_launch_script` → `resolved.dir`). A freshly started child session has no roster
file, so every start fell to `LegacyUntailored`, the many-call path, and logged nothing about it. On
2026-12-20 a start on the Coder workspace `remote-big`, whose script was installed and probed, made 28
remote calls of about 7 s each. Worktree scripts (`worktree_scripts_for_launch`) were read from the same wrong
directory. A roster that could not be read or parsed also fell back silently
(`cached_script_for_launch`'s `.ok()?`).

## Decision (operator, 2026-12-20): a host-level store, no migration

Launch scripts belong to a host, not to a session. They move to one file per OS user's tddy home:
**`<tddy home>/hosts/launch-scripts.yaml`** (`tddy_host_roster::LaunchScriptStore`), keyed by the
roster host id (host-scope scripts and their installed hash) and by host id plus repository key
(worktree scripts).

- `HostRoster`'s put / get / install / probe / worktree put / worktree get keep their API and
  their "the host must be on the caller's roster" check, and read and write the host-level store
  under the caller's tddy home (`resolved.base`).
- The start and the resume gate read the same store under the session's tddy home, so whoever
  installed the script, every session started or resumed on that host takes the one call.
- **No migration.** Copies an older version cached in a session's `host-roster.yaml` are
  **not read**. Their keys stay in the file (carried through rewrites by `RosterRecord.extra`) and
  nothing uses them. **After this lands, the operator re-runs `PutHostLaunchScript` +
  `InstallHostLaunchScripts` once per host** (and `PutHostWorktreeLaunchScript` per host and
  repository); until then those hosts start on the many-call path, as an untailored host does.

Rejected: reading the caller's (orchestrator's) roster. That is still a per-caller cache: a start with no home caller,
or a second orchestrator, finds nothing. Also rejected: reading the project's `home_session_id` roster, which
does not hold the script when an orchestrator other than the project home installed it (the
2026-12-20 case).

## Changes

- `tddy-host-roster`: new `launch_script_store` module (`LaunchScriptStore`, `LaunchScriptRecord`,
  `LAUNCH_SCRIPTS_FILE`). `RosterRecord` loses `launch_scripts` / `worktree_scripts`, and
  `HostRosterStore` loses its launch-script methods. `HostRosterDeps` gains `launch_scripts`.
- `tddy-agent-launch`: `gate_for_launch`, `cached_script_for_launch` and
  `worktree_scripts_for_launch` read `LaunchScriptStore` under the tddy home and return a
  `Result`: a store that cannot be read or parsed **fails the start or resume**, naming the file.
  The gate's decision is logged at INFO with the session and host id (`OneCall`,
  `LegacyUntailored`, `LegacyExplicit`).
- `tddy-daemon`: the roster wiring constructs the store.

## Not in scope

- Starting the hook-log follower right after the PTY spawn (2026-12-20 diagnosis Q3a). It is a
  different seam (`harness_launch.rs` / `remote_agent_launch.rs` follower timing), so it is left for its own change.
- Folding the target tooling resolve and the shim install into the manifest (a true 1-call
  launch), and batching the workspace phase's calls.

## Acceptance

- `tddy-session-lifecycle/tests/host_launch_one_call_start_acceptance.rs`: a home session puts
  and installs the start script through the real `HostRoster`. A child session started on that ssh
  host runs the installed script once, framed with the child's manifest, and the many-call path never
  starts the agent.
- `tddy-agent-launch` gate unit tests: the gate reads the host-level store whichever session
  starts; a corrupt store fails the gate; `legacy_connect` still wins.

## TODO

- [x] Changeset: this document
- [x] Failing acceptance test (red)
- [ ] Implementation (green)
- [ ] Scoped verification: `./test -p tddy-host-roster -p tddy-agent-launch -p tddy-session-lifecycle`
- [ ] Wrap into package docs at `/pr`
