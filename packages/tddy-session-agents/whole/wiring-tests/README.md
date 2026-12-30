# tddy-session-agents wiring tests

Suites that open a coding agent's conversation through the real headless driver of
`tddy-agent-backend` — an implementation the roster crate's own tests may not depend on now that
it takes the drivers as the `ConversationDrivers` port (#flat-t4 60).

## Testing

```bash
scripts/bazel-run.sh test //packages/tddy-session-agents/whole/wiring-tests:all
```
