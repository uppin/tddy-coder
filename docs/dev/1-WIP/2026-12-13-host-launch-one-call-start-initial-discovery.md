# Initial discovery — host-launch one-call start (n3)

## Exploration 1 — whole work

See the whole-work conclusions: `place_slot_files_and_pointer` and
`resume_cli_harness_session` in `packages/tddy-agent-launch` make one remote
call per placed file; the Coder one-shot wrapper in
`packages/tddy-remote-shell/src/coder/one_shot.rs` already frames stdin as
counted base64 lines because a Coder pty never delivers EOF.

## Exploration 2 — node seams

- The manifest is one JSON object: session id, worktree path, slot files with
  contents, system prompt, hooks, agent argv, environment and orchestrator
  reporting data. It is base64-encoded with an explicit byte length and end
  marker on stdin, so a pty cannot eat or rewrite it.
- The script prints one JSON result line: tmux session name, agent pid where
  it knows it, and the pointer it wrote. Partial progress lines on stderr map
  to the existing `StartPhase` and `remote_call` stream events.
- The gate runs before the call: no cached script, no installed hash, or a
  mismatch fails the start and names `legacy_connect`. Nothing falls back.
