# A target agent's session token is visible in the target's process list

**Status:** open · **Found:** 2026-12-20 · **Category:** Security · **Source:** `#start-tab` n2 (#1272)

On the legacy (many-call) launch path, `target_login_exec`
(`packages/tddy-agent-launch/src/remote_agent_launch.rs`) passes the agent's environment as
assignments inside the remote command: `exec "${SHELL:-/bin/sh}" -lc 'exec env -i … NAME='\''value'\'' …'`.
`TDDY_REMOTE_SESSION_TOKEN` is among them, so while the login shell and `env` run, the token is in
their argv on the target: any user who can list processes there can read it.

#1272 (`#start-tab` 2/8) keeps the value out of what the daemon *records* about the call (its
`scrub_credentials` masks secret-named assignments). It does not change what is sent: the token
still travels in argv. It was deferred there because that node is about recording a call, and moving
the environment off argv changes how every target agent is launched.

**Routes:** send the environment on stdin or in an owner-only file the remote command sources and
removes (the one-call path already frames its manifest on stdin, `launch_manifest::frame_manifest`),
or point the agent at the daemon-renewed token file (#1249) instead of passing the token itself.
