# 2026-12-21 — Whose identity runs a target tab's transport client? (question for the operator)

**Category:** Open question
**Source:** the in-process spawn audit for the supervised mint fix (`fix/mint-conversation-as-session-user`)

## What happens

A tab on a session's **target** runs its transport client (`ssh` or `coder ssh`) on this host:
[`spawn_rendered_client_tab`](../../../packages/tddy-cli-sessions/src/cli_session_manager/launch.rs)
passes `os_user: None`, so on a supervised host the client is a local PTY of the daemon's own
account. The main agent of the same session, by contrast, is spawned by the supervisor as the user.

## Question for the operator

Should a target tab's ssh/coder transport client run **as the daemon** or **as the session's
user**? The answer decides whose ssh keys, agent socket, `known_hosts` and Coder credentials the
tab connects with:

- **As the daemon**: one identity for every user's targets, kept by the daemon (today's behaviour).
- **As the user**: the user's own keys and `known_hosts`, the same identity the user's own terminal
  would use. The client is then spawned through the supervisor like every other user process.

## Expected

Once answered, the client is spawned the chosen way on purpose, and the choice is written down in
the `tddy-cli-sessions` docs.
