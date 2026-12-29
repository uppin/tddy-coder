# tddy-subagent-worktree-whole-wiring-tests

Flat-dependency class: `wiring_tests_only` (`testonly`). Tests of `tddy-subagent-worktree` that need a second deep
module, so `tddy-subagent-worktree` itself carries no edge to it:

- `run_in_conversation_acceptance.rs` drives `run_in_conversation` with `tddy-tool-engine`'s `execute_tool`, so a
  `Write` really writes and a `Shell` job really runs.
- `conversation_calls_acceptance.rs` drives `GitConversationCalls`, the `ConversationCalls` port's git
  implementation, around the same `execute_tool`.

The fixture is `tddy-subagent-worktree`'s `tests/support/`, compiled in by path.
