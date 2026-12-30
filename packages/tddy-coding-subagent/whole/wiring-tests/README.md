# tddy-coding-subagent wiring tests

Suites that drive a real ACP or headless driver of `tddy-agent-backend` (over the stub ACP
agent) — an implementation the subagent crate's own tests may not depend on now that it takes
the conversation as the `ConversationDriver` port (#flat-t4 18).

## Testing

```bash
scripts/bazel-run.sh test //packages/tddy-coding-subagent/whole/wiring-tests:all
```
