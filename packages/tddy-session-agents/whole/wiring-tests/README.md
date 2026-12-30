# tddy-session-agents wiring tests

Suites that open a coding agent's conversation through the real headless driver of
`tddy-agent-backend` — an implementation the roster crate's own tests may not depend on now that
it takes the drivers as the `ConversationDrivers` port (#flat-t4 60).

`agent_session_status_inference_unit` asserts that a record published on the daemon kernel's
`AgentActivityHub` reaches the inference store, so it runs here over the real hub: the roster crate
holds only the activity ports (#flat-t4 65).

## Testing

```bash
scripts/bazel-run.sh test //packages/tddy-session-agents/whole/wiring-tests:all
```
