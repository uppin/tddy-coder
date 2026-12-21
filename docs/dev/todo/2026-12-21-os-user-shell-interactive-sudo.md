# 2026-12-21 — `OsUserShell::interactive` becomes another user with `sudo`, not the supervisor

**Category:** Known defect (latent)
**Source:** the in-process spawn audit for the supervised mint fix (`fix/mint-conversation-as-session-user`)

## What happens

[`OsUserShell::interactive`](../../../packages/tddy-spawn/src/os_user_shell.rs) builds a local PTY
argv of `sudo -u <user> /bin/sh -c <command>` to run an interactive command as the session's user.
It already carries `TODO(agent-key-loader)`. On a supervised host the daemon's account has no sudo
rights, and the rule is that the supervisor spawns every user process. Today only target shells
reach it (`remote_agent_launch.rs`), never the daemon host, so nothing is broken yet.

## Expected

The first caller that drives an interactive command on the daemon host as another user gets it from
the supervisor's PTY spawn (`supervisor_pty`, as the main agent's terminal does), and the `sudo`
argv is removed.
