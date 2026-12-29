# tddy-agent-backend spawn-env

`env_non_empty`: an environment variable's value, or `None` when it is unset or blank. A **library**:
one rule about what a spawn environment said, shared by callers that may not depend on each other,
and re-exported as `tddy_agent_backend::spawn_env`.

## Testing

```bash
scripts/bazel-run.sh test //packages/tddy-agent-backend/spawn-env:tddy-agent-backend-spawn-env-unit
```
