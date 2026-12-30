# tddy-presenter-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-presenter` that need the real
workflow engine, so `tddy-presenter` itself carries no edge to it:

- `agent_session_transitions.rs` runs one agent-driven session and checks what the engine's controller
  commits for the agent's `transition` calls.
