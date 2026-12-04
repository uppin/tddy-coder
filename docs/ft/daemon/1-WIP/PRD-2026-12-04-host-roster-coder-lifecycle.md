# A Coder workspace host advertises its lifecycle and starts or stops as a task - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#host-roster` 3/10 (`feature/host-roster/coder-lifecycle`)

## Affected Features

- [docs/ft/web/hosts-screen.md](../../web/hosts-screen.md) — derived Coder hosts (listing unchanged)
- [docs/ft/daemon/background-tasks.md](../background-tasks.md) — a new task kind `host_start` / `host_stop`

## Summary

Hosts gain an optional **lifecycle**: per host, the daemon advertises which operations work
(start, stop, scheduled-shutdown set / extend / cancel) and reports a power state (running, stopped,
starting, stopping, failed, unknown) plus the scheduled shutdown time when there is one. A **Coder
workspace** host supports start and stop: each runs `coder start` / `coder stop -y` as a tddy task
(n1's logged process) with the build log streaming live into the task, and returns the task id. A
daemon host and an SSH host advertise no lifecycle operation.

## Background

Nothing starts, stops or reads the auto-stop of a Coder workspace today: the transport passes
`--disable-autostart`, the REST listing reads only `latest_build.status`, and a stopped workspace is
simply "unusable".

## Proposed Changes

### What's Changing

- A `HostLifecycle` port in `tddy-host-service` (capabilities, state, start, stop, and the three
  schedule operations that by default refuse as unsupported), with a resolver from a host id
  (`<parent>/coder/<account>/<owner>/<ws>`, `<parent>/ssh/<alias>`, a daemon instance id) to a provider.
- A Coder provider: state over REST (`GET /api/v2/users/{owner}/workspace/{name}`: build status and
  transition, `deadline`, `ttl_ms`); start/stop through the `coder` CLI as logged-process tasks with
  `CODER_URL` / `CODER_SESSION_TOKEN` set on the child only. The REST client is in
  `tddy-host-service` (`reqwest` approved 2026-12-04).
- `HostService`: `GetHostLifecycle`, `StartHost`, `StopHost` (returns `task_id` and the daemon that
  holds it), routed to the host's parent daemon like every per-host RPC. A refused operation names
  the reason ("this host cannot be started: SSH hosts have no lifecycle").
- Start/stop tasks are labelled `host = <host id>` and kept (n1 retention).

### What's Staying the Same

`--disable-autostart` on every session transport (a session never starts a workspace implicitly);
derived-host listing and `usable`; Coder scheduled shutdown stays unsupported until n7.

## Impact Analysis

### Technical Impact

`tddy-host-service` (port, Coder provider, REST client, handlers), `tddy-service` (`host.proto`),
daemon wiring. Status words are unverified against a real deployment
(`docs/dev/todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md`).

### User Impact

None in the UI yet (n10). Agents get it in n9.

## Implementation Plan

One PR: port + resolver + Coder provider + 3 RPCs + wiring + tests against a fake deployment and a
stub `coder` binary.

## Acceptance Criteria

- [ ] `GetHostLifecycle` for a running Coder workspace reports running, advertises start and stop,
      reports the build deadline as the scheduled shutdown, and advertises no schedule operation.
- [ ] `StartHost` on a stopped workspace returns a task id; the task's log carries the CLI's output
      live, and it completes with exit 0; the next state read reports starting/running.
- [ ] A `coder` exit non-zero fails the task with the exit code and its last lines readable.
- [ ] `StartHost`/`StopHost` on an SSH or daemon host is refused with a reason naming the host kind.
- [ ] A host id on another daemon is served by that daemon.

## References

- `docs/dev/1-WIP/2026-12-04-host-roster-coder-lifecycle.md` (changeset)
