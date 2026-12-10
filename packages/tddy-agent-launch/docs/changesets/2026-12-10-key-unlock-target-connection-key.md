# 2026-12-10 — The target connection key is settled on the daemon host before ssh

**Type:** Feature

The daemon reaches a plain-ssh target with `ssh -o BatchMode=yes <alias>`, so a connection key
that is locked and missing from the daemon host's agent failed every start, resume and reconnect
with `Permission denied (publickey)` — before the target's own git key was ever looked at. From
this change on, before anything dials the target, the daemon settles the connection key on the
daemon host as the session's OS user, through the loader the clone and the target's git key
already share (`tddy_ssh_key::settle_key_for_ssh_host`):

- `target_connection_key.rs` — `connection_destination` is the shell's alias plus the options every
  dial carries (`SshShell::ssh_options`); `settle_the_connection_key` runs the check over that
  destination and maps the refusal to the start's `Status` (`FAILED_PRECONDITION` naming the key,
  the alias and `ssh-add <key>`, `UNAVAILABLE` for a host the settle could not reach).
- The start settles in `start_cli_harness`, after the target shell is resolved and before
  `agent_to_launch`'s probe — the first dial. The resume and the reconnect settle in
  `resume_session_reporting_to`'s `AgentCli` branch, before either resume dispatch: the wait is
  `MidSession` for a re-attach-only reconnect of a session that still runs, `AtStart` otherwise.
- The prompting keeps the existing fail-fast rules: a start keeps `start_key_prompting`'s rule
  (extracted into a private helper both builders share, behaviour unchanged), with the operation
  `TargetConnection`; a resume always has someone to ask and fails fast only with no askpass
  endpoint.
- The daemon-host settle runs as the session's OS user (`OsUserShell` over the spawn backend, the
  agent socket from `WellKnownAgentSockets`), loading through `KeySite::DaemonHost` with the
  configured `ssh_keys.agent_lifetime_seconds`. A session that forwards its agent is settled too:
  forwarding moves keys into the target, and the daemon host still dials out.
- A Coder target is never checked — `settle_the_connection_key` takes an `SshShell`, which states
  the skip as a type — and a session with no target is never checked.

Acceptance: `tests/target_connection_key_acceptance.rs`, five tests the operator approved
2026-12-09 — the destination; a locked key asked for at the start wait and loaded into the daemon
host's agent (real `ssh-keygen` and `ssh-agent` on a throwaway login, `ssh -G` stood in); a
reconnect asked with the mid-session wait; an agent-tool start refused fast; a key already in the
agent raising no prompt.

Not done here, on purpose: `opencode_cli_spawn/resume.rs` is untouched (claimed by its split);
`launch_on_target` gained no branch; the target-side git key and the agent-tool start policy are
n7's.

Debt recorded: `resume_session_reporting_to` grew 220 → 248 production lines —
`complexity-svc-resume-session-resume-session-at-session-coordinate.md` carries the measurement
and stays open, unclaimed.
